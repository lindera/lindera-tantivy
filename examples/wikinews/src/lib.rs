//! What the programs `index` and `server` share: the index of the articles of Wikinews, and the
//! three ways to search it. Start reading here.
//!
//! The index is a directory with:
//!
//! - `tantivy/`: a Tantivy index with one document for each article. Its fields `title` and
//!   `text` index the base forms of the content words, with `LinderaTokenizer`; its fields
//!   `pairs` and `particles` index, for the same title and text, the dependency pairs that
//!   Lindera finds between the words;
//! - `vectors.bin`: one embedding for each article;
//! - `wikinews.json`: the dump and the embedding model that the index was made with.
//!
//! The ways to search are:
//!
//! - the keywords: an OR of the words of the query, ranked by BM25;
//! - the vectors: the articles nearest to the embedding of the query, by the cosine distance;
//! - the hybrid: reciprocal rank fusion (RRF) of the two rankings.
//!
//! With the dependencies on, the keywords also raise an article for each dependency pair of
//! the query that it has.
//!
//! What a dependency pair is: in a Japanese sentence, each bunsetsu, a content word with the
//! particles that follow it, depends on a later one. In 犬が人を噛んだ, 犬が and 人を both
//! depend on 噛んだ. Lindera finds these dependencies, and turns each into a token, a pair:
//!
//! - `犬>噛む` and `人>噛む`: the word that depends, and the word it depends on, in their base
//!   forms;
//! - `犬/が>噛む` and `人/を>噛む`: the same with the particle, which tells who bites from who
//!   is bitten. 人が犬を噛んだ has the same words, and the same pairs of the first form, but its
//!   pairs of the second form are `人/が>噛む` and `犬/を>噛む`.
//!
//! The words alone say that an article has 犬, 人 and 噛む somewhere; a pair says that they
//! relate as they do in the query.
//!
//! Why two ways, and a hybrid of them:
//!
//! - A search by keywords finds the articles that have the words of the query. It is exact,
//!   and good for names and rare words, but it misses an article that says the same thing in
//!   other words.
//! - A search by vectors turns the query and each article into a list of numbers, an
//!   embedding, with a language model that puts texts of a similar meaning near each other. It
//!   finds an article in other words, but can miss the one that has the very name that was
//!   asked for.
//! - The hybrid takes the best of each ranking, so that an article that either way finds comes
//!   up, and one that both find comes first.
//!
//! Japanese is written without spaces between the words, so a search engine cannot split it
//! by itself. `LinderaTokenizer` of lindera-tantivy gives Tantivy a tokenizer that splits
//! Japanese text into words with a dictionary: that is what makes the search by keywords work
//! here. Tantivy has no search by vectors, so the embeddings are in a file of their own, and
//! this file compares the query with every one of them ([`Vectors::nearest`]).

pub mod dump;
pub mod embedder;
pub mod resources;
pub mod server;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use lindera::LinderaResult;
use lindera::analysis::token_filter::japanese_base_form::JapaneseBaseFormTokenFilter;
use lindera::analysis::token_filter::japanese_dependency::JapaneseDependencyTokenFilter;
use lindera::analysis::token_filter::japanese_dependency_pair::{
    JapaneseDependencyPairTokenFilter, PairForm,
};
use lindera::analysis::token_filter::{BoxTokenFilter, TokenFilter};
use lindera::dictionary::load_dictionary;
use lindera::mode::Mode as SegmenterMode;
use lindera::segmenter::Segmenter;
use lindera::token::Token;
use lindera_tantivy::tokenizer::LinderaTokenizer;
use serde::{Deserialize, Serialize};
use tantivy::collector::sort_key::{SortBySimilarityScore, SortByStaticFastValue};
use tantivy::collector::{DocSetCollector, TopDocs};
use tantivy::query::{BooleanQuery, ConstScoreQuery, Occur, Query, TermQuery};
use tantivy::schema::{
    FAST, Field, INDEXED, IndexRecordOption, STORED, Schema, TextFieldIndexing, TextOptions, Value,
};
use tantivy::snippet::{SnippetGenerator, collapse_overlapped_ranges};
use tantivy::tokenizer::{TextAnalyzer, TokenStream};
use tantivy::{
    DocAddress, Index, IndexReader, IndexWriter, Order, Score, Searcher, TantivyDocument, Term,
};

use crate::embedder::Embedder;

/// The error of the example: any error, with its message. A program of a few files has no use
/// for a type of its own for each failure; what matters is that the message reaches the user.
pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// The result of a function of the example.
pub type Result<T> = std::result::Result<T, Error>;

/// Where a build with the feature `embedded` has the dictionary, and the model of the
/// dependency filter: inside the program. Given in place of a path, it reads them from there.
pub const EMBEDDED: &str = "embedded://ipadic";

/// The first levels of `part_of_speech` of the content words of IPADIC: the nouns, the verbs
/// and the adjectives. The fields `title` and `text` keep these, and turn each into its base
/// form: 起きた and 起きます are both indexed as 起きる, so a query with one form finds a text
/// with another, and particles such as が and を, which every text has, are left out of the
/// index.
const CONTENT_WORDS: [&str; 3] = ["名詞", "動詞", "形容詞"];

/// What the keywords add to the score of an article, with the dependencies on, for each pair
/// of the query that it has: 0.25 for a pair without the particle, and 0.5 more when it has
/// the pair with the particle too. These are the weights of `examples/dependency_pairs.rs`,
/// which the repository measured on a set of quiz questions (the page "Measuring the
/// Weights" of its documentation): there, a constant for each pair raised the quality of the ranking
/// a little, and reliably, over the words alone.
pub const WEIGHT_PAIR: Score = 0.25;
pub const WEIGHT_PARTICLE: Score = 0.5;

/// The embedding model of the example, its revision on the Hugging Face Hub, and the prefixes
/// that its card gives for a query and for a document. The revision is fixed, so that the
/// example makes the same embeddings whenever it is run. The model was trained with these
/// prefixes, to tell a short query from a long document; leaving them out makes its results
/// worse.
pub const MODEL: &str = "cl-nagoya/ruri-v3-30m";
pub const REVISION: &str = "24899e5de370b56d179604a007c0d727bf144504";
pub const QUERY_PREFIX: &str = "検索クエリ: ";
pub const DOCUMENT_PREFIX: &str = "検索文書: ";

/// The constant of RRF, and the number of articles that the hybrid takes from each ranking.
/// 60 is the constant of the paper that proposed RRF (Cormack, Clarke and Büttcher, 2009), and
/// what most implementations use. The hybrid looks deeper than the results it shows, because
/// an article at the 30th place of both rankings can deserve a place among the first ten.
pub const RRF_K: usize = 60;
pub const CANDIDATES: usize = 100;

/// The longest snippet, in bytes of UTF-8, and the number of characters of the opening of a
/// text that stands in for one when the keywords find no word in the text. Tantivy measures a
/// snippet in bytes, and a Japanese character takes three: 360 bytes are about 120 characters.
const SNIPPET_BYTES: usize = 360;
const OPENING_CHARACTERS: usize = 120;

/// The names of the tokenizers of the fields, as they are registered in the index.
const WORDS: &str = "words";
const PAIRS: &str = "pairs";
const PARTICLES: &str = "particles";

/// The files of an index, in its directory.
const TANTIVY: &str = "tantivy";
const VECTORS: &str = "vectors.bin";
const META: &str = "wikinews.json";

/// An article, as [`dump::read_dump`] gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct Article {
    /// The id of the page on Wikinews.
    pub id: u64,
    pub title: String,
    pub text: String,
    pub categories: Vec<String>,
    /// When the page was made, such as `2016-05-19T02:16:04Z`, or nothing.
    pub created: String,
}

/// The text of an article that is embedded: its title, then its text.
pub fn document_text(article: &Article) -> String {
    format!("{}\n{}", article.title, article.text)
}

/// What an index was made with. The program `index` writes it, so that `server` reads the
/// dictionary, and embeds a query, as the articles were, without being told again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    /// The date of the dump, such as `20261129`, or nothing.
    pub dump: String,
    /// The embedding model, its revision, its prefixes, and the longest input that it was
    /// given, in tokens.
    pub model: String,
    pub revision: String,
    pub query_prefix: String,
    pub document_prefix: String,
    pub max_tokens: usize,
    /// The dictionary and the model of the dependency filter: each a path, or [`EMBEDDED`].
    pub dictionary: String,
    pub dependency_model: String,
    /// The number of numbers of an embedding.
    pub dimension: usize,
}

/// A way to search.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Keyword,
    Vector,
    Hybrid,
}

impl Mode {
    /// The ways to search, by their names in the API.
    pub const NAMES: [&'static str; 3] = ["keyword", "vector", "hybrid"];
}

impl FromStr for Mode {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self> {
        match name {
            "keyword" => Ok(Mode::Keyword),
            "vector" => Ok(Mode::Vector),
            "hybrid" => Ok(Mode::Hybrid),
            _ => Err(format!(
                "a way to search that is not one of {}: {name}",
                Mode::NAMES.join(", ")
            )
            .into()),
        }
    }
}

/// A token filter that keeps the content words, the tokens whose `part_of_speech` is one of
/// [`CONTENT_WORDS`]. It is the filter of `examples/dependency_pairs.rs`.
#[derive(Clone)]
struct ContentWords;

impl TokenFilter for ContentWords {
    fn name(&self) -> &'static str {
        "content_words"
    }

    fn apply(&self, tokens: &mut Vec<Token<'_>>) -> LinderaResult<()> {
        tokens.retain_mut(|token| {
            token
                .get("part_of_speech")
                .is_some_and(|part_of_speech| CONTENT_WORDS.contains(&part_of_speech))
        });
        Ok(())
    }
}

/// The tokenizer of the fields `title` and `text`: the words of a text with the dictionary at
/// `dictionary`, then their base forms, then the content words alone.
fn words_tokenizer(dictionary: &str) -> Result<LinderaTokenizer> {
    let mut tokenizer = LinderaTokenizer::from_segmenter(Segmenter::new(
        SegmenterMode::Normal,
        load_dictionary(dictionary)?,
        None,
    ));
    tokenizer.append_token_filter(BoxTokenFilter::from(JapaneseBaseFormTokenFilter::new()));
    tokenizer.append_token_filter(BoxTokenFilter::from(ContentWords));
    Ok(tokenizer)
}

/// The tokenizer of a field of dependency pairs of the form `form`: the token filter
/// `japanese_dependency`, which groups the words into bunsetsu and finds the bunsetsu that
/// each depends on, then `japanese_dependency_pair`, which replaces the words by one token for
/// each dependency.
///
/// A Tantivy token holds a text, its offsets and its position, and nothing of a dependency;
/// making each dependency a token is what lets an index have them, and makes a search for a
/// pair a search for a term like any other.
fn pairs_tokenizer(dictionary: &str, model: &str, form: PairForm) -> Result<LinderaTokenizer> {
    let mut tokenizer = LinderaTokenizer::from_segmenter(Segmenter::new(
        SegmenterMode::Normal,
        load_dictionary(dictionary)?,
        None,
    ));
    let dependency = if model == EMBEDDED {
        JapaneseDependencyTokenFilter::from_embedded("ipadic")?
    } else {
        JapaneseDependencyTokenFilter::from_path(Path::new(model))?
    };
    tokenizer.append_token_filter(BoxTokenFilter::from(dependency));
    tokenizer.append_token_filter(BoxTokenFilter::from(
        JapaneseDependencyPairTokenFilter::new(form),
    ));
    Ok(tokenizer)
}

/// The fields of the Tantivy index.
#[derive(Clone, Copy)]
struct Fields {
    id: Field,
    title: Field,
    text: Field,
    pairs: Field,
    particles: Field,
    categories: Field,
    created: Field,
}

/// The schema of the Tantivy index, and its fields.
///
/// An index keeps, for each term of a field, the list of the documents that have it (an
/// inverted index), so that a search reads the lists of the terms of the query instead of
/// every document. The title and the text of an article go into four fields, each with its
/// own tokenizer, which decides what the terms of the field are.
fn schema() -> (Schema, Fields) {
    // The words of the title and of the text, with how often each is in the document, which
    // BM25 needs. `set_stored` keeps the text itself too, to show it in a result.
    let words = TextOptions::default()
        .set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer(WORDS)
                .set_index_option(IndexRecordOption::WithFreqs),
        )
        .set_stored();
    // The pairs: whether a document has a pair is all that the search asks, so the index has
    // neither their frequencies nor the text.
    let pairs = |tokenizer: &str| {
        TextOptions::default().set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer(tokenizer)
                .set_index_option(IndexRecordOption::Basic),
        )
    };
    let mut builder = Schema::builder();
    let fields = Fields {
        // The id is indexed, to find the document of an id; stored, to read it from a
        // document; and a fast field, a column that a search can sort by.
        id: builder.add_u64_field("id", INDEXED | STORED | FAST),
        title: builder.add_text_field("title", words.clone()),
        text: builder.add_text_field("text", words),
        pairs: builder.add_text_field("pairs", pairs(PAIRS)),
        particles: builder.add_text_field("particles", pairs(PARTICLES)),
        categories: builder.add_text_field("categories", STORED),
        created: builder.add_text_field("created", STORED),
    };
    (builder.build(), fields)
}

/// Registers the tokenizers of the fields in `index`, with the dictionary and the model of the
/// dependency filter of `meta`.
///
/// A Tantivy index names the tokenizer of a field in its schema, and does not keep the
/// tokenizer itself: every program that opens the index has to register them again, under the
/// same names, before it writes or searches.
fn register_tokenizers(index: &Index, meta: &Meta) -> Result<()> {
    let tokenizers = index.tokenizers();
    tokenizers.register(WORDS, words_tokenizer(&meta.dictionary)?);
    tokenizers.register(
        PAIRS,
        pairs_tokenizer(&meta.dictionary, &meta.dependency_model, PairForm::Word)?,
    );
    tokenizers.register(
        PARTICLES,
        pairs_tokenizer(
            &meta.dictionary,
            &meta.dependency_model,
            PairForm::WordParticle,
        )?,
    );
    Ok(())
}

/// The embeddings of the articles: for each article, its id and a vector of `dimension`
/// floating-point numbers.
pub struct Vectors {
    ids: Vec<u64>,
    /// The vectors, one after another: that of `ids[i]` is `values[i * dimension..][..dimension]`.
    values: Vec<f32>,
    dimension: usize,
}

impl Vectors {
    /// No embeddings yet, for vectors of `dimension` numbers.
    fn new(dimension: usize) -> Self {
        Vectors {
            ids: Vec::new(),
            values: Vec::new(),
            dimension,
        }
    }

    /// Adds the embedding of the article `id`.
    fn push(&mut self, id: u64, embedding: &[f32]) -> Result<()> {
        if embedding.len() != self.dimension {
            return Err(format!(
                "an embedding of {} numbers, where the index has {}",
                embedding.len(),
                self.dimension
            )
            .into());
        }
        self.ids.push(id);
        self.values.extend_from_slice(embedding);
        Ok(())
    }

    /// The number of the embeddings.
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Whether there is no embedding.
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// The embedding of the article `id`.
    pub fn get(&self, id: u64) -> Option<&[f32]> {
        let index = self.ids.iter().position(|other| *other == id)?;
        Some(&self.values[index * self.dimension..][..self.dimension])
    }

    /// Writes the embeddings into `path`: for each article, its id as 8 bytes, then its
    /// numbers as 4 bytes each, all little-endian.
    fn write(&self, path: &Path) -> Result<()> {
        let mut bytes = Vec::with_capacity(self.ids.len() * (8 + 4 * self.dimension));
        for (id, vector) in self.ids.iter().zip(self.values.chunks(self.dimension)) {
            bytes.extend_from_slice(&id.to_le_bytes());
            for value in vector {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        Ok(fs::write(path, bytes)?)
    }

    /// Reads the embeddings that [`Vectors::write`] wrote into `path`.
    fn read(path: &Path, dimension: usize) -> Result<Self> {
        let bytes = fs::read(path)?;
        let size = 8 + 4 * dimension;
        if dimension == 0 || bytes.len() % size != 0 {
            return Err(format!(
                "{} is not a file of embeddings of {dimension} numbers",
                path.display()
            )
            .into());
        }
        let mut vectors = Vectors::new(dimension);
        for record in bytes.chunks_exact(size) {
            let (id, values) = record.split_at(8);
            vectors.ids.push(u64::from_le_bytes(id.try_into()?));
            // `as_chunks` gives the bytes four by four, as arrays, which is what
            // `from_le_bytes` takes.
            for value in values.as_chunks::<4>().0 {
                vectors.values.push(f32::from_le_bytes(*value));
            }
        }
        Ok(vectors)
    }

    /// The `limit` articles nearest to `embedding`, nearest first: pairs of the id and the
    /// cosine distance.
    ///
    /// This is a k-nearest-neighbour (KNN) search. It compares the query with every vector,
    /// which is exact, and fast enough for some thousands of articles; an index for millions
    /// of vectors would look at a part of them, and give up being exact.
    ///
    /// With the cosine distance, two vectors that point the same way are at the distance 0,
    /// and the distance grows as the angle between them does; their lengths do not count.
    /// Articles at the same distance come in the order of their ids, so that the same search
    /// always gives the same order.
    pub fn nearest(&self, embedding: &[f32], limit: usize) -> Vec<(u64, f32)> {
        let length = |vector: &[f32]| vector.iter().map(|x| x * x).sum::<f32>().sqrt();
        let query_length = length(embedding);
        let mut distances: Vec<(u64, f32)> = self
            .ids
            .iter()
            .zip(self.values.chunks(self.dimension))
            .map(|(id, vector)| {
                let dot: f32 = vector.iter().zip(embedding).map(|(a, b)| a * b).sum();
                let lengths = length(vector) * query_length;
                // A vector of the length 0 points nowhere: it is put at the distance of a
                // right angle.
                let cosine = if lengths > 0.0 { dot / lengths } else { 0.0 };
                (*id, 1.0 - cosine)
            })
            .collect();
        distances.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        distances.truncate(limit);
        distances
    }
}

/// Makes an index: the program `index` adds the articles to it, chunk by chunk.
pub struct Builder {
    directory: PathBuf,
    writer: IndexWriter,
    fields: Fields,
    vectors: Vectors,
    meta: Meta,
}

impl Builder {
    /// A new index in `directory`, which is made, and has to be empty.
    pub fn create(directory: &Path, meta: Meta) -> Result<Self> {
        let tantivy = directory.join(TANTIVY);
        fs::create_dir_all(&tantivy)?;
        let (schema, fields) = schema();
        let index = Index::create_in_dir(&tantivy, schema)?;
        register_tokenizers(&index, &meta)?;
        // The writer keeps the documents in memory, up to this number of bytes, before it
        // writes them into a segment, a part of the index, on the disk. It splits the texts
        // into words and parses their dependencies in several threads.
        let writer = index.writer(100_000_000)?;
        Ok(Builder {
            directory: directory.to_path_buf(),
            writer,
            fields,
            vectors: Vectors::new(meta.dimension),
            meta,
        })
    }

    /// Adds `articles` and their `embeddings`.
    pub fn add(&mut self, articles: &[Article], embeddings: &[Vec<f32>]) -> Result<()> {
        // A `zip` of two lists stops at the end of the shorter one, and would drop the rest
        // of the longer without a word.
        if articles.len() != embeddings.len() {
            return Err(format!(
                "{} articles and {} embeddings",
                articles.len(),
                embeddings.len()
            )
            .into());
        }
        for (article, embedding) in articles.iter().zip(embeddings) {
            let mut document = TantivyDocument::default();
            document.add_u64(self.fields.id, article.id);
            // The same title and text go into the field of the words and into the two fields
            // of the pairs: each field runs them through its own tokenizer. A field can have
            // several values, here the title and the text for the pairs.
            document.add_text(self.fields.title, &article.title);
            document.add_text(self.fields.text, &article.text);
            for field in [self.fields.pairs, self.fields.particles] {
                document.add_text(field, &article.title);
                document.add_text(field, &article.text);
            }
            for category in &article.categories {
                document.add_text(self.fields.categories, category);
            }
            document.add_text(self.fields.created, &article.created);
            self.writer.add_document(document)?;
            self.vectors.push(article.id, embedding)?;
        }
        Ok(())
    }

    /// Writes what was added so far to the disk. A tokenizer cannot return an error to
    /// Tantivy, so one that fails stops its thread, and the failure shows here.
    pub fn commit(&mut self) -> Result<()> {
        self.writer.commit()?;
        Ok(())
    }

    /// Completes the index: commits the articles, and writes the embeddings and what the
    /// index was made with.
    pub fn finish(mut self) -> Result<()> {
        self.writer.commit()?;
        // Tantivy merges the segments of an index into fewer, larger ones in threads of its
        // own; the index is complete when they are done.
        self.writer.wait_merging_threads()?;
        self.vectors.write(&self.directory.join(VECTORS))?;
        fs::write(
            self.directory.join(META),
            serde_json::to_string_pretty(&self.meta)?,
        )?;
        Ok(())
    }
}

/// The dependency pairs of a query: those without the particle, and those with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QueryPairs {
    pub pairs: Vec<String>,
    pub particles: Vec<String>,
}

impl QueryPairs {
    /// All the pairs, those without the particle first.
    pub fn all(&self) -> Vec<String> {
        self.pairs.iter().chain(&self.particles).cloned().collect()
    }
}

/// An article that the keywords found.
#[derive(Clone, Debug, PartialEq)]
pub struct KeywordHit {
    pub id: u64,
    /// The score: that of the words, plus what the pairs add.
    pub score: Score,
    /// The part of the score that the words give, by BM25.
    pub words: Score,
    /// The pairs of the query that the article has.
    pub pairs: Vec<String>,
}

/// The place and the score of a result in the ranking of the keywords.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KeywordPlace {
    pub place: usize,
    pub score: Score,
    pub words: Score,
    pub pairs: Vec<String>,
}

/// The place and the distance of a result in the ranking of the vectors.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct VectorPlace {
    pub place: usize,
    pub distance: f32,
}

/// One result of a search: an article, and where each ranking has it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    pub id: u64,
    pub title: String,
    /// The address of the article on Wikinews.
    pub url: String,
    pub created: String,
    pub categories: Vec<String>,
    /// Pieces of the text, each with whether it is a word that matches. A page marks the
    /// words without reading the text as HTML.
    pub snippet: Vec<(String, bool)>,
    /// The score in the way of the search, higher being better: that of the keywords, the
    /// cosine similarity (1 - distance) for the vectors, or the score of RRF for the hybrid.
    pub score: f64,
    /// Where the keywords and the vectors have the article, or nothing for a ranking that
    /// does not have it, or that the way of the search did not make.
    pub keyword: Option<KeywordPlace>,
    pub vector: Option<VectorPlace>,
}

/// The answer to a search, which the server gives as JSON.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SearchResult {
    pub query: String,
    pub mode: Mode,
    /// Whether the keywords counted the dependency pairs of the query.
    pub dependency: bool,
    /// The words of the query that the keywords looked for.
    pub terms: Vec<String>,
    /// The dependency pairs of the query, when they are used.
    pub pairs: Vec<String>,
    pub results: Vec<Entry>,
    /// The time that the search took, which the server adds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub milliseconds: Option<f64>,
}

/// An index that is open to search.
pub struct Store {
    index: Index,
    reader: IndexReader,
    fields: Fields,
    vectors: Vectors,
    meta: Meta,
}

impl Store {
    /// Opens the index of `directory`, which [`Builder`] made.
    pub fn open(directory: &Path) -> Result<Self> {
        let meta: Meta = serde_json::from_str(&fs::read_to_string(directory.join(META))?)?;
        let index = Index::open_in_dir(directory.join(TANTIVY))?;
        register_tokenizers(&index, &meta)?;
        let (_, fields) = schema();
        // A reader gives searchers, each a view of the index as it was when the searcher was
        // made. A searcher can be used from several threads at once.
        let reader = index.reader()?;
        let vectors = Vectors::read(&directory.join(VECTORS), meta.dimension)?;
        Ok(Store {
            index,
            reader,
            fields,
            vectors,
            meta,
        })
    }

    /// What the index was made with.
    pub fn meta(&self) -> &Meta {
        &self.meta
    }

    /// The embeddings of the articles.
    pub fn vectors(&self) -> &Vectors {
        &self.vectors
    }

    /// The number of the articles.
    pub fn articles(&self) -> u64 {
        self.reader.searcher().num_docs()
    }

    /// The number of different dependency pairs without the particle, which tells that the
    /// fields of the pairs were filled.
    pub fn different_pairs(&self) -> Result<usize> {
        let searcher = self.reader.searcher();
        // Each segment has its own list of terms; a pair can be in several.
        let mut pairs = HashSet::new();
        for segment in searcher.segment_readers() {
            let inverted_index = segment.inverted_index(self.fields.pairs)?;
            let mut terms = inverted_index.terms().stream()?;
            while terms.advance() {
                pairs.insert(terms.key().to_vec());
            }
        }
        Ok(pairs.len())
    }

    /// The tokens that the tokenizer of `field` makes of `query`, each once, sorted.
    ///
    /// For 地震が起きました, the field `text` gives the words 地震 and 起きる, `pairs` the pair
    /// 地震>起きる, and `particles` the pair 地震/が>起きる.
    ///
    /// Splitting the query with the very tokenizer of the field matters: a word that is split
    /// in another way than the index split it is never found. And each token is taken once: a
    /// query that has a pair twice would otherwise count it twice.
    fn analyze(&self, field: Field, query: &str) -> Result<Vec<String>> {
        let mut tokenizer = self.index.tokenizer_for_field(field)?;
        let mut stream = tokenizer.token_stream(query);
        let mut tokens = BTreeSet::new();
        while stream.advance() {
            tokens.insert(stream.token().text.clone());
        }
        Ok(tokens.into_iter().collect())
    }

    /// The words of `query` as the index has them: the base forms of its content words.
    pub fn terms(&self, query: &str) -> Result<Vec<String>> {
        self.analyze(self.fields.text, query)
    }

    /// The dependency pairs of `query`.
    pub fn pairs(&self, query: &str) -> Result<QueryPairs> {
        Ok(QueryPairs {
            pairs: self.analyze(self.fields.pairs, query)?,
            particles: self.analyze(self.fields.particles, query)?,
        })
    }

    /// The query of Tantivy for an OR of `terms` in the title and in the text.
    ///
    /// Each word is a `TermQuery` in each of the two fields, and `Occur::Should` makes the
    /// whole an OR: an article need not have every word, and one that has more of them scores
    /// higher. The words are not given to `QueryParser`, which would read `AND`, `-`, `"` and
    /// others in a query as its own syntax.
    fn words_query(&self, terms: &[String]) -> BooleanQuery {
        let mut clauses: Vec<(Occur, Box<dyn Query>)> = Vec::new();
        for term in terms {
            for field in [self.fields.title, self.fields.text] {
                clauses.push((
                    Occur::Should,
                    Box::new(TermQuery::new(
                        Term::from_field_text(field, term),
                        IndexRecordOption::WithFreqs,
                    )),
                ));
            }
        }
        BooleanQuery::new(clauses)
    }

    /// The pairs of `pairs`, each with its field and what it adds to a score.
    fn weighted(&self, pairs: &QueryPairs) -> Vec<(Term, String, Score)> {
        let terms = |field: Field, pairs: &[String], weight: Score| {
            pairs
                .iter()
                .map(|pair| (Term::from_field_text(field, pair), pair.clone(), weight))
                .collect::<Vec<_>>()
        };
        let mut weighted = terms(self.fields.pairs, &pairs.pairs, WEIGHT_PAIR);
        weighted.extend(terms(
            self.fields.particles,
            &pairs.particles,
            WEIGHT_PARTICLE,
        ));
        weighted
    }

    /// The articles that have one of `terms` or more, best first.
    ///
    /// Without `pairs`, the dependencies are off: the score is that of the words, and no
    /// article has a pair.
    ///
    /// BM25 is the usual score of a full-text search. An article scores higher when it has a
    /// word of the query more often, when the word is rare among all the articles, so that it
    /// tells more, and when the article is short, so that the word is a larger part of it.
    /// Tantivy computes it for the title and for the text, and adds the two.
    ///
    /// With `pairs`, as [`Store::pairs`] gives them, an article gets [`WEIGHT_PAIR`] more for
    /// each pair of the query that it has, and [`WEIGHT_PARTICLE`] more for each pair with the
    /// particle. The pairs reorder the articles that the words find, and find none by
    /// themselves: an article with the words of the query in the relation of the query comes
    /// above one that has the same words apart from each other.
    pub fn keyword(
        &self,
        terms: &[String],
        limit: usize,
        pairs: Option<&QueryPairs>,
    ) -> Result<Vec<KeywordHit>> {
        if terms.is_empty() || limit == 0 {
            return Ok(Vec::new());
        }
        let searcher = self.reader.searcher();
        let weighted = pairs.map(|pairs| self.weighted(pairs)).unwrap_or_default();

        // The words are a clause that an article must match, which is what finds it. Each pair
        // is a clause that it may match: `ConstScoreQuery` gives the same score, the weight, to
        // every article that has the pair, where a `TermQuery` alone would give its BM25.
        // Tantivy adds the scores of the clauses that an article matches. A pair is a
        // `TermQuery`, never a string for `QueryParser`: the tokenizer of these fields would
        // parse 地震>起きる as a sentence and make other pairs of it, or none.
        let mut clauses: Vec<(Occur, Box<dyn Query>)> =
            vec![(Occur::Must, Box::new(self.words_query(terms)))];
        for (term, _, weight) in &weighted {
            let pair = TermQuery::new(term.clone(), IndexRecordOption::Basic);
            clauses.push((
                Occur::Should,
                Box::new(ConstScoreQuery::new(Box::new(pair), *weight)),
            ));
        }
        let query = BooleanQuery::new(clauses);

        // The best `limit` by the score, the higher the better; among equals, the smallest
        // id first, so that the same search always gives the same order. Without the second
        // key, equals come in the order of their places in the index, which changes from one
        // index to another.
        let collector = TopDocs::with_limit(limit).order_by((
            (SortBySimilarityScore, Order::Desc),
            (SortByStaticFastValue::<u64>::for_field("id"), Order::Asc),
        ));
        let top: Vec<((Score, Option<u64>), DocAddress)> = searcher.search(&query, &collector)?;

        // For each pair of the query, the articles that have it. A query has few pairs, so
        // these are few searches, each of one term.
        let mut having = Vec::new();
        for (term, pair, weight) in weighted {
            let documents = searcher.search(
                &TermQuery::new(term, IndexRecordOption::Basic),
                &DocSetCollector,
            )?;
            having.push((pair, weight, documents));
        }

        let mut hits = Vec::new();
        for ((score, id), address) in top {
            let id = id.ok_or("a document of the index has no id")?;
            let matched: Vec<&(String, Score, HashSet<DocAddress>)> = having
                .iter()
                .filter(|(_, _, documents)| documents.contains(&address))
                .collect();
            // What is left of the score without what the pairs added is the BM25 of the
            // words. An article without a pair keeps its score as it is, to the last bit.
            let bonus: Score = matched.iter().map(|(_, weight, _)| weight).sum();
            hits.push(KeywordHit {
                id,
                score,
                words: if matched.is_empty() {
                    score
                } else {
                    score - bonus
                },
                pairs: matched.iter().map(|(pair, _, _)| pair.clone()).collect(),
            });
        }
        Ok(hits)
    }

    /// The `limit` articles nearest to `embedding`: see [`Vectors::nearest`].
    pub fn vector(&self, embedding: &[f32], limit: usize) -> Vec<(u64, f32)> {
        self.vectors.nearest(embedding, limit)
    }

    /// The document of the article `id`.
    fn document(&self, searcher: &Searcher, id: u64) -> Result<TantivyDocument> {
        let query = TermQuery::new(
            Term::from_field_u64(self.fields.id, id),
            IndexRecordOption::Basic,
        );
        let found = searcher.search(&query, &TopDocs::with_limit(1).order_by_score())?;
        let (_, address) = found
            .first()
            .ok_or_else(|| format!("no article {id} in the index"))?;
        Ok(searcher.doc(*address)?)
    }

    /// A piece of `text` around the words of `generator` that it has, as pieces for a page, or
    /// `None` when it has none of them.
    ///
    /// To make a snippet, Tantivy tokenizes the text again, which costs far more than the
    /// search itself. So the snippets are made for the few articles that are shown, and not
    /// for the hundred that the hybrid takes from the keywords.
    fn snippet(
        &self,
        generator: &SnippetGenerator,
        tokenizer: &mut TextAnalyzer,
        text: &str,
    ) -> Option<Vec<(String, bool)>> {
        let snippet = generator.snippet(text);
        if snippet.highlighted().is_empty() {
            return None;
        }
        // The fragment of Tantivy runs from the start of a token to the end of another. The
        // tokens here are the content words, so it would end before the particles and the
        // full stop that follow its last word: `widen` gives them back.
        let fragment = snippet.fragment_range();
        let mut starts = Vec::new();
        let mut stream = tokenizer.token_stream(text);
        while stream.advance() {
            starts.push(stream.token().offset_from);
        }
        let window = widen(&fragment, &starts, text.len());
        // The ranges to mark are counted from the start of the fragment; `pieces` wants them
        // from the start of the text.
        let marks: Vec<Range<usize>> = collapse_overlapped_ranges(snippet.highlighted())
            .into_iter()
            .map(|range| fragment.start + range.start..fragment.start + range.end)
            .collect();
        Some(pieces(text, window, &marks))
    }

    /// Searches the articles for `query` in the way `mode`.
    ///
    /// With `dependency`, the keywords, alone or in the hybrid, count the dependency pairs of
    /// the query too. The vectors do not use them, so `dependency` changes nothing in the way
    /// [`Mode::Vector`].
    pub fn search(
        &self,
        embedder: &dyn Embedder,
        query: &str,
        mode: Mode,
        limit: usize,
        dependency: bool,
    ) -> Result<SearchResult> {
        // 1. The rankings. The keywords and the vectors each make one, as deep as the results
        //    that are shown; the hybrid makes both, deeper, to fuse them.
        let depth = if mode == Mode::Hybrid {
            CANDIDATES.max(limit)
        } else {
            limit
        };
        let dependency = dependency && mode != Mode::Vector;
        let mut terms = Vec::new();
        let mut pairs = None;
        let mut by_keyword = Vec::new();
        let mut by_vector = Vec::new();
        if mode != Mode::Vector {
            terms = self.terms(query)?;
            if dependency {
                pairs = Some(self.pairs(query)?);
            }
            by_keyword = self.keyword(&terms, depth, pairs.as_ref())?;
        }
        if mode != Mode::Keyword {
            by_vector = self.vector(&embedder.query(query)?, depth);
        }

        // 2. For each id, where it is in each ranking. The place of the first is 1.
        let keyword_of: HashMap<u64, KeywordPlace> = by_keyword
            .iter()
            .enumerate()
            .map(|(index, hit)| {
                let place = KeywordPlace {
                    place: index + 1,
                    score: hit.score,
                    words: hit.words,
                    pairs: hit.pairs.clone(),
                };
                (hit.id, place)
            })
            .collect();
        let vector_of: HashMap<u64, VectorPlace> = by_vector
            .iter()
            .enumerate()
            .map(|(index, (id, distance))| {
                let place = VectorPlace {
                    place: index + 1,
                    distance: *distance,
                };
                (*id, place)
            })
            .collect();

        // 3. The order of the results, as pairs of an id and a score, higher being better.
        let mut ranked: Vec<(u64, f64)> = match mode {
            Mode::Keyword => by_keyword
                .iter()
                .map(|hit| (hit.id, f64::from(hit.score)))
                .collect(),
            Mode::Vector => by_vector
                .iter()
                .map(|(id, distance)| (*id, f64::from(1.0 - distance)))
                .collect(),
            Mode::Hybrid => rrf(
                &[
                    by_keyword.iter().map(|hit| hit.id).collect(),
                    by_vector.iter().map(|(id, _)| *id).collect(),
                ],
                RRF_K,
            ),
        };
        ranked.truncate(limit);

        // 4. The articles of the first `limit` of them, read from the index by their ids, with
        //    a snippet for those that the keywords found.
        let searcher = self.reader.searcher();
        let generator = if terms.is_empty() {
            None
        } else {
            let mut generator =
                SnippetGenerator::create(&searcher, &self.words_query(&terms), self.fields.text)?;
            generator.set_max_num_chars(SNIPPET_BYTES);
            Some(generator)
        };
        let mut tokenizer = self.index.tokenizer_for_field(self.fields.text)?;
        let mut results = Vec::new();
        for (id, score) in ranked {
            let document = self.document(&searcher, id)?;
            let string = |field: Field| {
                document
                    .get_first(field)
                    .and_then(|value| value.as_str())
                    .unwrap_or_default()
                    .to_string()
            };
            let text = string(self.fields.text);
            let keyword = keyword_of.get(&id).cloned();
            // The keywords give a snippet around the words that match. An article that the
            // vectors alone found has no such word, and one that the keywords found by its
            // title may have none in its text: both show the opening of the text.
            let snippet = match (&keyword, &generator) {
                (Some(_), Some(generator)) => self.snippet(generator, &mut tokenizer, &text),
                _ => None,
            }
            .unwrap_or_else(|| opening(&text));
            results.push(Entry {
                id,
                title: string(self.fields.title),
                // Wikinews shows the page of an id at this address.
                url: format!("https://ja.wikinews.org/?curid={id}"),
                created: string(self.fields.created),
                categories: document
                    .get_all(self.fields.categories)
                    .filter_map(|value| value.as_str())
                    .map(str::to_string)
                    .collect(),
                snippet,
                score,
                keyword,
                vector: vector_of.get(&id).cloned(),
            });
        }
        Ok(SearchResult {
            query: query.to_string(),
            mode,
            dependency,
            terms,
            pairs: pairs.map(|pairs| pairs.all()).unwrap_or_default(),
            results,
            milliseconds: None,
        })
    }
}

/// The reciprocal rank fusion of `rankings`, each a list of ids, best first.
///
/// The score of an id is the sum of 1 / (k + place) over the rankings that have it, the place
/// of the first being 1. The result has the pairs of an id and its score, best first; among
/// equals, the smallest id comes first. Two ids have the same score when they have the same
/// places, in whatever rankings, so nothing else tells them apart.
///
/// The scores of the two ways cannot be added as they are: a BM25 score may be 12.3 and a
/// cosine distance 0.21, on scales that have nothing in common. RRF uses the places alone, so
/// it needs no scale. With k = 60, the first of a ranking gives 1/61, about 0.0164, and the
/// tenth 1/70, about 0.0143. An article at the tenth place of both rankings scores 2/70, about
/// 0.0286, and passes one that is the first of one ranking and missing from the other: being
/// found by both ways counts for more than being the best of one.
pub fn rrf(rankings: &[Vec<u64>], k: usize) -> Vec<(u64, f64)> {
    let mut scores: HashMap<u64, f64> = HashMap::new();
    for ranking in rankings {
        for (index, id) in ranking.iter().enumerate() {
            let place = index + 1;
            *scores.entry(*id).or_default() += 1.0 / (k + place) as f64;
        }
    }
    let mut fused: Vec<(u64, f64)> = scores.into_iter().collect();
    // The score first, the higher the better; then the id.
    fused.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    fused
}

/// The range `fragment` of a text of `length` bytes, made wider up to the tokens around it:
/// `starts` has the offsets where the tokens of the text start.
///
/// A fragment that starts at the first token of the text takes what is before it, and every
/// fragment takes what follows its last token, up to the next token or to the end of the text.
fn widen(fragment: &Range<usize>, starts: &[usize], length: usize) -> Range<usize> {
    let start = if starts.iter().any(|start| *start < fragment.start) {
        fragment.start
    } else {
        0
    };
    let end = starts
        .iter()
        .copied()
        .filter(|start| *start >= fragment.end)
        .min()
        .unwrap_or(length);
    start..end
}

/// The part `window` of `text` as pieces, each with whether it is one of `marks`, the ranges
/// of the words that match, in their order. A side of the window that is not a side of the
/// text gets `…`.
///
/// For 大きな地震が起きた with the marks of 地震 and 起き, the result is `[("大きな", false),
/// ("地震", true), ("が", false), ("起き", true), ("た", false)]`.
fn pieces(text: &str, window: Range<usize>, marks: &[Range<usize>]) -> Vec<(String, bool)> {
    let mut result: Vec<(String, bool)> = Vec::new();
    // Adds a piece, joined to the last one when both are of the same kind.
    let mut add = |piece: &str, matched: bool| {
        if piece.is_empty() {
            return;
        }
        match result.last_mut() {
            Some((last, kind)) if *kind == matched => last.push_str(piece),
            _ => result.push((piece.to_string(), matched)),
        }
    };
    if window.start > 0 {
        add("…", false);
    }
    let mut position = window.start;
    for mark in marks {
        // A mark outside the window, or over the last one, has no piece of its own.
        if mark.start < position || mark.end > window.end {
            continue;
        }
        add(&text[position..mark.start], false);
        add(&text[mark.clone()], true);
        position = mark.end;
    }
    add(&text[position..window.end], false);
    if window.end < text.len() {
        add("…", false);
    }
    result
}

/// The opening of `text` as one piece without a match, with `…` when the text goes on.
fn opening(text: &str) -> Vec<(String, bool)> {
    let mut characters = text.chars();
    let mut opening: String = characters.by_ref().take(OPENING_CHARACTERS).collect();
    if characters.next().is_some() {
        opening.push('…');
    }
    vec![(opening, false)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rrf_sums_the_reciprocals_of_the_places() {
        let fused = rrf(&[vec![1, 2, 3], vec![2, 4]], RRF_K);
        let ids: Vec<u64> = fused.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, [2, 1, 4, 3]);
        let scores: HashMap<u64, f64> = fused.into_iter().collect();
        assert!((scores[&2] - (1.0 / 62.0 + 1.0 / 61.0)).abs() < 1e-12);
        assert!((scores[&1] - 1.0 / 61.0).abs() < 1e-12);
        assert!((scores[&4] - 1.0 / 62.0).abs() < 1e-12);
        assert!((scores[&3] - 1.0 / 63.0).abs() < 1e-12);
    }

    #[test]
    fn rrf_puts_equals_in_the_order_of_their_ids() {
        // 6 is the second of one ranking and the third of the other, and 5 the third and the
        // second: the same places, and so the same score. 9 and 8 are each the first of one
        // ranking alone.
        let ids: Vec<u64> = rrf(&[vec![9, 6, 5], vec![8, 5, 6]], RRF_K)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        assert_eq!(ids, [5, 6, 8, 9]);
    }

    #[test]
    fn pieces_splits_a_text_at_the_marks() {
        let text = "大きな地震が起きた";
        // 地震 is the bytes 9 to 15, and 起き the bytes 18 to 24.
        assert_eq!(
            pieces(text, 0..text.len(), &[9..15, 18..24]),
            [
                ("大きな".to_string(), false),
                ("地震".to_string(), true),
                ("が".to_string(), false),
                ("起き".to_string(), true),
                ("た".to_string(), false),
            ]
        );
    }

    #[test]
    fn pieces_keeps_a_text_without_marks() {
        assert_eq!(pieces("本文", 0..6, &[]), [("本文".to_string(), false)]);
    }

    #[test]
    fn pieces_tells_where_the_window_cuts_the_text() {
        let text = "大きな地震が起きた";
        // One mark, a range of bytes: not the numbers from 9 to 15, which clippy suspects.
        #[allow(clippy::single_range_in_vec_init)]
        let marks = [9..15];
        assert_eq!(
            pieces(text, 9..18, &marks),
            [
                ("…".to_string(), false),
                ("地震".to_string(), true),
                ("が…".to_string(), false),
            ]
        );
    }

    #[test]
    fn widen_takes_what_is_around_the_tokens() {
        // The tokens of 東北で地震が起きた。 start at 0 (東北), 9 (地震) and 15 (起き).
        let starts = [0, 9, 15];
        // A fragment of the first two tokens goes on to the start of the third.
        assert_eq!(widen(&(0..15), &starts, 30), 0..15);
        assert_eq!(widen(&(0..12), &starts, 30), 0..15);
        // A fragment of the last token goes on to the end of the text.
        assert_eq!(widen(&(15..21), &starts, 30), 15..30);
        // A fragment of the first token of a text that starts with something else takes it.
        assert_eq!(widen(&(3..9), &[3, 12], 30), 0..12);
    }

    #[test]
    fn opening_cuts_a_long_text() {
        assert_eq!(opening("本文"), [("本文".to_string(), false)]);
        let long = "あ".repeat(OPENING_CHARACTERS + 1);
        let (cut, matched) = &opening(&long)[0];
        assert_eq!(cut.chars().count(), OPENING_CHARACTERS + 1);
        assert!(cut.ends_with('…'));
        assert!(!matched);
    }

    #[test]
    fn vectors_put_the_nearest_first() {
        let mut vectors = Vectors::new(2);
        vectors.push(3, &[0.0, 1.0]).unwrap();
        vectors.push(2, &[1.0, 0.0]).unwrap();
        vectors.push(1, &[1.0, 0.0]).unwrap();
        vectors.push(4, &[0.0, 0.0]).unwrap();
        let nearest = vectors.nearest(&[2.0, 0.0], 3);
        // The two at the distance 0 come in the order of their ids, then the vector of the
        // length 0, which is put at a right angle, as the article 3 is.
        assert_eq!(nearest, [(1, 0.0), (2, 0.0), (3, 1.0)]);
        assert!(vectors.push(5, &[1.0]).is_err());
    }

    #[test]
    fn vectors_are_read_as_they_were_written() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(VECTORS);
        let mut vectors = Vectors::new(3);
        vectors.push(7, &[0.25, -1.5, 3.0]).unwrap();
        vectors.push(1 << 40, &[1.0, 2.0, 4.0]).unwrap();
        vectors.write(&path).unwrap();
        let read = Vectors::read(&path, 3).unwrap();
        assert_eq!(read.len(), 2);
        assert_eq!(read.get(7), Some(&[0.25, -1.5, 3.0][..]));
        assert_eq!(read.get(1 << 40), Some(&[1.0, 2.0, 4.0][..]));
        assert_eq!(read.get(8), None);
        // A file of another dimension does not divide into records.
        assert!(Vectors::read(&path, 2).is_err());
    }

    #[test]
    fn a_mode_has_its_name_of_the_api() {
        for name in Mode::NAMES {
            let mode: Mode = name.parse().unwrap();
            assert_eq!(serde_json::to_string(&mode).unwrap(), format!("\"{name}\""));
        }
        assert!("other".parse::<Mode>().is_err());
    }
}
