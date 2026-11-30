//! Search with dependency pairs: the dependencies that the token filter
//! `japanese_dependency` finds, made into terms by the token filter
//! `japanese_dependency_pair` and indexed in fields of their own, boost the
//! documents of a query.
//!
//! A Tantivy token holds only the text, the offsets and the position, so the
//! dependencies themselves cannot reach an index. `japanese_dependency_pair`
//! replaces the tokens of a text with one token for each bunsetsu that depends
//! on another, a pair of words such as `頭痛>治す`, so `LinderaTokenizer` with
//! the two filters is the tokenizer of a field of pairs. The example has a field
//! for each form of the filter:
//!
//! - `pairs_a`, with the pairs A of `PairForm::Word` (`form: word`), such as
//!   `頭痛>治す`;
//! - `pairs_b`, with the pairs B of `PairForm::WordParticle`
//!   (`form: word_particle`), such as `頭痛/を>治す`.
//!
//! A document has its text as it is in the field `text` and in the two fields
//! of pairs. The pairs of a query are the tokens that `Index::tokenizer_for_field`
//! gives for it, each taken once: a text that has a pair twice gives it twice,
//! and a document would get the boost of the pair twice. Each pair is a
//! `TermQuery`. `QueryParser` does not fit a field of pairs: it makes a phrase of
//! a text that gives two pairs or more.
//!
//! `japanese_dependency_pair` reads what `japanese_dependency` wrote on the
//! tokens, and returns an error for a text that has a token when
//! `japanese_dependency` is not before it. A Tantivy tokenizer cannot return an
//! error, so `LinderaTokenizer` panics on it. In an index, `add_document` returns
//! `Ok`, the thread that indexes the document panics, and `commit` returns only
//! "An error occurred in a thread": the message of the filter is in the output
//! of the panic only.
//!
//! The section "Search with dependency pairs" of the README shows the output and
//! how to read it. The first argument chooses the dictionary, `ipadic` (the
//! default) or `unidic`, and the build has to embed it and its model. Run it
//! with IPADIC:
//!
//! ```shell
//! cargo run --example dependency_pairs --features embed-ipadic,embed-dependency-ipadic
//! ```
//!
//! or with UniDic:
//!
//! ```shell
//! cargo run --example dependency_pairs --features embed-unidic,embed-dependency-unidic -- unidic
//! ```

#[cfg(feature = "dependency")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    example::run()
}

#[cfg(not(feature = "dependency"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Ok(())
}

#[cfg(feature = "dependency")]
mod example {
    use std::collections::{BTreeMap, BTreeSet};
    use std::error::Error;

    use lindera::LinderaResult;
    use lindera::analysis::token_filter::japanese_base_form::JapaneseBaseFormTokenFilter;
    use lindera::analysis::token_filter::japanese_dependency::JapaneseDependencyTokenFilter;
    use lindera::analysis::token_filter::japanese_dependency_pair::{
        JapaneseDependencyPairTokenFilter, PairForm,
    };
    use lindera::analysis::token_filter::{BoxTokenFilter, TokenFilter};
    use lindera::dictionary::load_dictionary;
    use lindera::mode::Mode;
    use lindera::segmenter::Segmenter;
    use lindera::token::Token;
    use lindera_tantivy::tokenizer::LinderaTokenizer;
    use tantivy::collector::TopDocs;
    use tantivy::query::{BooleanQuery, ConstScoreQuery, Occur, Query, TermQuery};
    use tantivy::schema::{
        Field, IndexRecordOption, STORED, STRING, Schema, TextFieldIndexing, TextOptions, Value,
    };
    use tantivy::tokenizer::TokenStream;
    use tantivy::{Index, Searcher, TantivyDocument, Term, doc};

    /// The documents: four on dogs that bite, three on cheap hotels near a
    /// station, and four on a medicine for a headache.
    const DOCUMENTS: [(&str, &str); 11] = [
        ("A1", "散歩中の犬が通行人を噛んだ。"),
        ("A2", "男が警察犬を噛んで逮捕された。"),
        ("A3", "人が犬を噛むとニュースになる。"),
        ("A4", "犬に噛まれた人が病院に運ばれた。"),
        ("B1", "安いホテルが駅の近くに多い。"),
        ("B2", "駅の近くの安い居酒屋とホテルを紹介する。"),
        ("B3", "ホテルは高いが、朝食は安い。"),
        ("C1", "この薬は頭痛を治す効果がある。"),
        ("C2", "頭痛を素早く治す市販薬の選び方を解説する。"),
        ("C3", "この薬を飲むと頭痛になることがある。"),
        ("C4", "頭痛は治さずに放置した。薬は嫌いだ。"),
    ];

    /// The queries, as a user would type them.
    const QUERIES: [(&str, &str); 3] = [
        ("Q1", "犬が人を噛んだ事件"),
        ("Q2", "駅に近い安いホテル"),
        ("Q3", "頭痛を治す薬"),
    ];

    /// The boost for each pair A of the query that a document has.
    const WEIGHT_A: f32 = 1.0;

    /// The boost for each pair B of the query that a document has. B names the
    /// particle, which tells the subject from the object, so it weighs more.
    const WEIGHT_B: f32 = 2.0;

    /// A dictionary that the example runs with.
    struct Dictionary {
        /// Its name, as in `embedded://<name>` and in the features
        /// `embed-<name>` and `embed-dependency-<name>`.
        name: &'static str,
        /// The first levels of `part_of_speech` of its content words, which
        /// the field text keeps.
        content_words: &'static [&'static str],
    }

    /// The dictionaries, the first being the default.
    ///
    /// The content words are the nouns, the verbs and the adjectives. UniDic
    /// gives a first level of their own to some words that IPADIC tags under
    /// these: 代名詞 (名詞,代名詞 in IPADIC), 形状詞 (名詞,形容動詞語幹) and
    /// 接尾辞 (名詞,接尾, 形容詞,接尾 and 動詞,接尾), such as 薬 in 市販薬.
    /// With these, the field text has the same words with both dictionaries.
    const DICTIONARIES: [Dictionary; 2] = [
        Dictionary {
            name: "ipadic",
            content_words: &["名詞", "動詞", "形容詞"],
        },
        Dictionary {
            name: "unidic",
            content_words: &["名詞", "代名詞", "形状詞", "動詞", "形容詞", "接尾辞"],
        },
    ];

    /// A token filter that keeps the content words, the tokens whose
    /// `part_of_speech` is one of the parts of speech it holds.
    ///
    /// `japanese_keep_tags` compares the whole tag of up to four levels, such as
    /// 名詞,一般,*,*, so it would need every tag of these to be listed.
    #[derive(Clone)]
    struct ContentWords(&'static [&'static str]);

    impl TokenFilter for ContentWords {
        fn name(&self) -> &'static str {
            "content_words"
        }

        fn apply(&self, tokens: &mut Vec<Token<'_>>) -> LinderaResult<()> {
            tokens.retain_mut(|token| {
                token
                    .get("part_of_speech")
                    .is_some_and(|part_of_speech| self.0.contains(&part_of_speech))
            });
            Ok(())
        }
    }

    /// Builds the tokenizer of a field of pairs of the form `form`:
    /// `LinderaTokenizer` with the token filter `japanese_dependency`, with the
    /// model that the feature `embed-dependency-<dictionary>` embeds, and the
    /// token filter `japanese_dependency_pair` after it.
    fn pair_tokenizer(dictionary: &str, form: PairForm) -> LinderaResult<LinderaTokenizer> {
        let mut tokenizer = LinderaTokenizer::from_segmenter(Segmenter::new(
            Mode::Normal,
            load_dictionary(&format!("embedded://{dictionary}"))?,
            None,
        ));
        tokenizer.append_token_filter(BoxTokenFilter::from(
            JapaneseDependencyTokenFilter::from_embedded(dictionary)?,
        ));
        tokenizer.append_token_filter(BoxTokenFilter::from(
            JapaneseDependencyPairTokenFilter::new(form),
        ));
        Ok(tokenizer)
    }

    /// The texts of the tokens that the tokenizer of `field` gives for `text`,
    /// as the index gets them.
    fn tokens(index: &Index, field: Field, text: &str) -> tantivy::Result<Vec<String>> {
        let mut tokenizer = index.tokenizer_for_field(field)?;
        let mut token_stream = tokenizer.token_stream(text);
        let mut tokens = Vec::new();
        while token_stream.advance() {
            tokens.push(token_stream.token().text.clone());
        }
        Ok(tokens)
    }

    /// The pairs of a text, each once.
    struct Pairs {
        /// The pairs A, from the field `pairs_a`.
        a: BTreeSet<String>,
        /// The pairs B, from the field `pairs_b`.
        b: BTreeSet<String>,
    }

    impl Pairs {
        /// The pairs of `text`, from the tokenizers of the fields `pairs_a` and
        /// `pairs_b`.
        fn of(index: &Index, pairs_a: Field, pairs_b: Field, text: &str) -> tantivy::Result<Self> {
            Ok(Self {
                a: tokens(index, pairs_a, text)?.into_iter().collect(),
                b: tokens(index, pairs_b, text)?.into_iter().collect(),
            })
        }
    }

    /// Joins the pairs of a set with spaces, for the output.
    fn joined<'a>(pairs: impl IntoIterator<Item = &'a String>) -> String {
        pairs
            .into_iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The names and the scores of the documents that `query` finds, best first.
    fn rank(
        searcher: &Searcher,
        query: &dyn Query,
        id: Field,
    ) -> tantivy::Result<Vec<(String, f32)>> {
        let top_docs = searcher.search(
            query,
            &TopDocs::with_limit(DOCUMENTS.len()).order_by_score(),
        )?;
        let mut ranking = Vec::new();
        for (score, address) in top_docs {
            let document: TantivyDocument = searcher.doc(address)?;
            let name = document
                .get_first(id)
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_string();
            ranking.push((name, score));
        }
        Ok(ranking)
    }

    pub fn run() -> Result<(), Box<dyn Error>> {
        // The dictionary that the first argument names, IPADIC without one.
        let name = std::env::args()
            .nth(1)
            .unwrap_or_else(|| DICTIONARIES[0].name.to_string());
        let dictionary = DICTIONARIES
            .iter()
            .find(|dictionary| dictionary.name == name)
            .ok_or_else(|| {
                let names: Vec<_> = DICTIONARIES
                    .iter()
                    .map(|dictionary| dictionary.name)
                    .collect();
                format!(
                    "unknown dictionary {name}: choose one of {}",
                    names.join(", ")
                )
            })?;
        let with_features = |error: lindera::error::LinderaError| {
            format!(
                "{error} (build the example with the features embed-{0} and embed-dependency-{0})",
                dictionary.name
            )
        };

        // The field text has the content words in their base forms; the fields
        // pairs_a and pairs_b have the pairs A and B of the same text.
        let pairs_options = |tokenizer: &str| {
            TextOptions::default().set_indexing_options(
                TextFieldIndexing::default()
                    .set_tokenizer(tokenizer)
                    .set_index_option(IndexRecordOption::Basic),
            )
        };
        let mut schema_builder = Schema::builder();
        let id = schema_builder.add_text_field("id", STRING | STORED);
        let text = schema_builder.add_text_field(
            "text",
            TextOptions::default()
                .set_indexing_options(
                    TextFieldIndexing::default()
                        .set_tokenizer("lang_ja")
                        .set_index_option(IndexRecordOption::WithFreqsAndPositions),
                )
                .set_stored(),
        );
        let pairs_a = schema_builder.add_text_field("pairs_a", pairs_options("pairs_a"));
        let pairs_b = schema_builder.add_text_field("pairs_b", pairs_options("pairs_b"));
        let index = Index::create_in_ram(schema_builder.build());

        let mut tokenizer = LinderaTokenizer::from_segmenter(Segmenter::new(
            Mode::Normal,
            load_dictionary(&format!("embedded://{}", dictionary.name)).map_err(with_features)?,
            None,
        ));
        tokenizer.append_token_filter(BoxTokenFilter::from(JapaneseBaseFormTokenFilter::new()));
        tokenizer.append_token_filter(BoxTokenFilter::from(ContentWords(dictionary.content_words)));
        index.tokenizers().register("lang_ja", tokenizer);
        index.tokenizers().register(
            "pairs_a",
            pair_tokenizer(dictionary.name, PairForm::Word).map_err(with_features)?,
        );
        index.tokenizers().register(
            "pairs_b",
            pair_tokenizer(dictionary.name, PairForm::WordParticle).map_err(with_features)?,
        );

        println!("## Documents");
        let mut document_pairs = BTreeMap::new();
        // One thread writes the index, so that the documents of the same score
        // are in the order they were added. With several threads, the segment
        // that a document goes to, and with it that order, changes from run to
        // run: A3 and A4 have the same score in Q1 with UniDic.
        let mut index_writer = index.writer_with_num_threads(1, 50_000_000)?;
        for (name, body) in DOCUMENTS {
            let pairs = Pairs::of(&index, pairs_a, pairs_b, body)?;
            println!("{name} {body}");
            println!("   A: {}", joined(&pairs.a));
            println!("   B: {}", joined(&pairs.b));
            index_writer.add_document(doc!(
                id => name,
                text => body,
                pairs_a => body,
                pairs_b => body,
            ))?;
            document_pairs.insert(name, pairs);
        }
        index_writer.commit()?;

        let reader = index.reader()?;
        let searcher = reader.searcher();

        println!();
        println!("## Queries");
        for (name, query_text) in QUERIES {
            let words = tokens(&index, text, query_text)?;
            let pairs = Pairs::of(&index, pairs_a, pairs_b, query_text)?;
            println!("{name} {query_text}");
            println!("   words: {}", words.join(" "));
            println!("   A: {}", joined(&pairs.a));
            println!("   B: {}", joined(&pairs.b));

            // By the words: BM25 over the field text, each word on its own.
            let by_words = BooleanQuery::new(
                words
                    .iter()
                    .map(|word| -> (Occur, Box<dyn Query>) {
                        (
                            Occur::Should,
                            Box::new(TermQuery::new(
                                Term::from_field_text(text, word),
                                IndexRecordOption::WithFreqs,
                            )),
                        )
                    })
                    .collect(),
            );

            // With the pairs: the documents of the words, each with a constant
            // added for each pair of the query that it has. The pairs reorder
            // the documents and add none.
            let mut clauses: Vec<(Occur, Box<dyn Query>)> =
                vec![(Occur::Must, Box::new(by_words.clone()))];
            for (terms, field, weight) in
                [(&pairs.a, pairs_a, WEIGHT_A), (&pairs.b, pairs_b, WEIGHT_B)]
            {
                for term in terms {
                    clauses.push((
                        Occur::Should,
                        Box::new(ConstScoreQuery::new(
                            Box::new(TermQuery::new(
                                Term::from_field_text(field, term),
                                IndexRecordOption::Basic,
                            )),
                            weight,
                        )),
                    ));
                }
            }
            let with_pairs = BooleanQuery::new(clauses);

            let left = rank(&searcher, &by_words, id)?;
            let right = rank(&searcher, &with_pairs, id)?;
            println!("   by the words    with the pairs");
            for (rank, ((left_name, left_score), (right_name, right_score))) in
                left.iter().zip(right.iter()).enumerate()
            {
                let matched = document_pairs
                    .get(right_name.as_str())
                    .map(|document| {
                        joined(
                            pairs
                                .a
                                .iter()
                                .filter(|term| document.a.contains(*term))
                                .chain(pairs.b.iter().filter(|term| document.b.contains(*term))),
                        )
                    })
                    .unwrap_or_default();
                let line = format!(
                    "   {}. {left_name} {left_score:5.2}    {}. {right_name} {right_score:5.2}  {matched}",
                    rank + 1,
                    rank + 1
                );
                println!("{}", line.trim_end());
            }
        }
        Ok(())
    }
}
