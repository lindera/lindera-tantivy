//! Tests of a field of dependency pairs: `LinderaTokenizer` with the token filters
//! `japanese_dependency` and `japanese_dependency_pair` of Lindera as the tokenizer of
//! a field, as in `examples/dependency_pairs.rs`.
//!
//! `japanese_dependency_pair` is in every build of Lindera, and `japanese_dependency`
//! in a build with the feature `dependency`. The tests of a field of pairs need a
//! dictionary and the model embedded for it, and those of a field without
//! `japanese_dependency` need IPADIC only.

#![cfg(any(
    feature = "embed-ipadic",
    all(feature = "embed-unidic", feature = "embed-dependency-unidic")
))]

use lindera::dictionary::load_dictionary;
use lindera::mode::Mode;
use lindera::segmenter::Segmenter;
use lindera_tantivy::tokenizer::LinderaTokenizer;
use tantivy::schema::{IndexRecordOption, TextFieldIndexing, TextOptions};

/// Two documents with the same words: a dog bites a man, and a man bites a dog.
const DOCUMENTS: [&str; 2] = ["犬が人を噛んだ。", "人が犬を噛んだ。"];

/// Builds a `LinderaTokenizer` of the embedded dictionary `dictionary` (such as
/// `ipadic`), without token filters.
fn lindera_tokenizer(dictionary: &str) -> LinderaTokenizer {
    let dictionary = load_dictionary(&format!("embedded://{dictionary}")).unwrap();
    LinderaTokenizer::from_segmenter(Segmenter::new(Mode::Normal, dictionary, None))
}

/// The options of a field of pairs, tokenized by the tokenizer registered as
/// `tokenizer`. A pair is searched as a term, so the field needs no positions.
fn pair_field_options(tokenizer: &str) -> TextOptions {
    TextOptions::default().set_indexing_options(
        TextFieldIndexing::default()
            .set_tokenizer(tokenizer)
            .set_index_option(IndexRecordOption::Basic),
    )
}

/// The fields of pairs with `japanese_dependency` and the model embedded for the
/// dictionary.
#[cfg(any(
    all(feature = "embed-ipadic", feature = "embed-dependency-ipadic"),
    all(feature = "embed-unidic", feature = "embed-dependency-unidic")
))]
mod with_dependency {
    use std::collections::BTreeSet;

    use lindera::analysis::token_filter::BoxTokenFilter;
    use lindera::analysis::token_filter::japanese_dependency::JapaneseDependencyTokenFilter;
    use lindera::analysis::token_filter::japanese_dependency_pair::{
        JapaneseDependencyPairTokenFilter, PairForm,
    };
    use lindera_tantivy::tokenizer::LinderaTokenizer;
    use tantivy::collector::TopDocs;
    use tantivy::query::{BooleanQuery, Occur, Query, TermQuery};
    use tantivy::schema::{Field, INDEXED, IndexRecordOption, STORED, Schema, Value};
    use tantivy::tokenizer::TokenStream;
    use tantivy::{Index, TantivyDocument, Term, doc};

    use super::{DOCUMENTS, lindera_tokenizer, pair_field_options};

    /// Builds the tokenizer of a field of pairs of the form `form`: a
    /// `LinderaTokenizer` of the embedded dictionary `dictionary` with
    /// `japanese_dependency`, with the model embedded for the dictionary, and
    /// `japanese_dependency_pair` after it.
    pub fn pair_tokenizer(dictionary: &str, form: PairForm) -> LinderaTokenizer {
        let mut tokenizer = lindera_tokenizer(dictionary);
        tokenizer.append_token_filter(BoxTokenFilter::from(
            JapaneseDependencyTokenFilter::from_embedded(dictionary).unwrap(),
        ));
        tokenizer.append_token_filter(BoxTokenFilter::from(
            JapaneseDependencyPairTokenFilter::new(form),
        ));
        tokenizer
    }

    /// An index of [`DOCUMENTS`], with a field of the pairs A (`PairForm::Word`), a
    /// field of the pairs B (`PairForm::WordParticle`), and the number of each
    /// document.
    struct PairIndex {
        index: Index,
        number: Field,
        pairs_a: Field,
        pairs_b: Field,
    }

    impl PairIndex {
        /// Indexes [`DOCUMENTS`] with the tokenizers of the fields of pairs of the
        /// embedded dictionary `dictionary`.
        fn new(dictionary: &str) -> Self {
            let mut schema_builder = Schema::builder();
            let number = schema_builder.add_u64_field("number", INDEXED | STORED);
            let pairs_a = schema_builder.add_text_field("pairs_a", pair_field_options("pairs_a"));
            let pairs_b = schema_builder.add_text_field("pairs_b", pair_field_options("pairs_b"));
            let index = Index::create_in_ram(schema_builder.build());
            index
                .tokenizers()
                .register("pairs_a", pair_tokenizer(dictionary, PairForm::Word));
            index.tokenizers().register(
                "pairs_b",
                pair_tokenizer(dictionary, PairForm::WordParticle),
            );

            let mut index_writer = index.writer_with_num_threads(1, 50_000_000).unwrap();
            for (number_of_document, text) in DOCUMENTS.iter().enumerate() {
                index_writer
                    .add_document(doc!(
                        number => number_of_document as u64,
                        pairs_a => *text,
                        pairs_b => *text,
                    ))
                    .unwrap();
            }
            index_writer.commit().unwrap();
            Self {
                index,
                number,
                pairs_a,
                pairs_b,
            }
        }

        /// The pairs of `text` that the tokenizer of `field` gives, each once.
        fn pairs(&self, field: Field, text: &str) -> BTreeSet<String> {
            let mut tokenizer = self.index.tokenizer_for_field(field).unwrap();
            let mut token_stream = tokenizer.token_stream(text);
            let mut pairs = BTreeSet::new();
            while token_stream.advance() {
                pairs.insert(token_stream.token().text.clone());
            }
            pairs
        }

        /// The numbers of the documents that have one of `pairs` in `field`, in
        /// order.
        fn find<'a>(&self, field: Field, pairs: impl IntoIterator<Item = &'a str>) -> Vec<u64> {
            let query = BooleanQuery::new(
                pairs
                    .into_iter()
                    .map(|pair| -> (Occur, Box<dyn Query>) {
                        (
                            Occur::Should,
                            Box::new(TermQuery::new(
                                Term::from_field_text(field, pair),
                                IndexRecordOption::Basic,
                            )),
                        )
                    })
                    .collect(),
            );
            let searcher = self.index.reader().unwrap().searcher();
            let top_docs = searcher
                .search(
                    &query,
                    &TopDocs::with_limit(DOCUMENTS.len()).order_by_score(),
                )
                .unwrap();
            let mut numbers: Vec<u64> = top_docs
                .into_iter()
                .map(|(_, address)| {
                    let document: TantivyDocument = searcher.doc(address).unwrap();
                    document
                        .get_first(self.number)
                        .and_then(|value| value.as_u64())
                        .unwrap()
                })
                .collect();
            numbers.sort_unstable();
            numbers
        }
    }

    /// Asserts that the fields of pairs of the embedded dictionary `dictionary` have
    /// the pairs of [`DOCUMENTS`] as their terms, and that the pairs B tell the
    /// subject from the object where the pairs A do not.
    pub fn assert_pairs_in_index(dictionary: &str) {
        let pair_index = PairIndex::new(dictionary);
        let (pairs_a, pairs_b) = (pair_index.pairs_a, pair_index.pairs_b);

        assert_eq!(
            pair_index.pairs(pairs_a, DOCUMENTS[0]),
            BTreeSet::from(["犬>噛む".to_string(), "人>噛む".to_string()]),
            "the pairs A of {} with {dictionary}",
            DOCUMENTS[0]
        );
        assert_eq!(
            pair_index.pairs(pairs_b, DOCUMENTS[0]),
            BTreeSet::from(["犬/が>噛む".to_string(), "人/を>噛む".to_string()]),
            "the pairs B of {} with {dictionary}",
            DOCUMENTS[0]
        );
        assert_eq!(
            pair_index.pairs(pairs_b, DOCUMENTS[1]),
            BTreeSet::from(["人/が>噛む".to_string(), "犬/を>噛む".to_string()]),
            "the pairs B of {} with {dictionary}",
            DOCUMENTS[1]
        );

        // A pair A does not tell the roles apart, and a pair B does.
        assert_eq!(
            pair_index.find(pairs_a, ["犬>噛む"]),
            [0, 1],
            "犬>噛む with {dictionary}"
        );
        assert_eq!(
            pair_index.find(pairs_b, ["犬/が>噛む"]),
            [0],
            "犬/が>噛む with {dictionary}"
        );
        assert_eq!(
            pair_index.find(pairs_b, ["人/が>噛む"]),
            [1],
            "人/が>噛む with {dictionary}"
        );

        // The pairs B of a query, from the tokenizer of the field, find the
        // document where the dog bites.
        let query = pair_index.pairs(pairs_b, "犬が人を噛んだ事件");
        assert_eq!(
            query,
            BTreeSet::from(["犬/が>噛む".to_string(), "人/を>噛む".to_string()]),
            "the pairs B of the query with {dictionary}"
        );
        assert_eq!(
            pair_index.find(pairs_b, query.iter().map(String::as_str)),
            [0],
            "the pairs B of the query with {dictionary}"
        );
    }
}

#[test]
#[cfg(all(feature = "embed-ipadic", feature = "embed-dependency-ipadic"))]
fn test_pairs_in_index_ipadic() {
    with_dependency::assert_pairs_in_index("ipadic");
}

#[test]
#[cfg(all(feature = "embed-unidic", feature = "embed-dependency-unidic"))]
fn test_pairs_in_index_unidic() {
    with_dependency::assert_pairs_in_index("unidic");
}

/// The tests with IPADIC only: the configuration file, `QueryParser`, and a field of
/// pairs without `japanese_dependency`.
#[cfg(feature = "embed-ipadic")]
mod ipadic {
    use lindera::analysis::token_filter::BoxTokenFilter;
    use lindera::analysis::token_filter::japanese_dependency_pair::{
        JapaneseDependencyPairTokenFilter, PairForm,
    };
    use lindera_tantivy::tokenizer::LinderaTokenizer;
    use tantivy::schema::Schema;
    use tantivy::{Index, doc};
    use tantivy_tokenizer_api::{TokenStream, Tokenizer};

    use super::{DOCUMENTS, lindera_tokenizer, pair_field_options};

    /// A token as Tantivy gets it: the text, the offsets, the position and the
    /// position length.
    type TantivyToken = (String, usize, usize, usize, usize);

    /// The tokens that `tokenizer` gives for `text`.
    fn tantivy_tokens(tokenizer: &mut LinderaTokenizer, text: &str) -> Vec<TantivyToken> {
        let mut token_stream = tokenizer.token_stream(text);
        let mut tokens = Vec::new();
        while token_stream.advance() {
            let token = token_stream.token();
            tokens.push((
                token.text.clone(),
                token.offset_from,
                token.offset_to,
                token.position,
                token.position_length,
            ));
        }
        tokens
    }

    /// A Lindera configuration file that names `japanese_dependency` and then
    /// `japanese_dependency_pair` gives the tokens of the tokenizer built in code.
    #[test]
    #[cfg(feature = "embed-dependency-ipadic")]
    fn test_pairs_from_file() {
        let config_file = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("japanese_dependency_pair.yml");
        let mut from_file = LinderaTokenizer::from_file(&config_file)
            .expect("from_file should load a configuration that names japanese_dependency_pair");
        let mut from_code =
            super::with_dependency::pair_tokenizer("ipadic", PairForm::WordParticle);

        // The pairs B of 犬が人を噛んだ。: 犬が (bytes 0 to 6) and 人を (6 to 12) depend
        // on 噛んだ。 (12 to 24).
        let expected: Vec<TantivyToken> = vec![
            ("犬/が>噛む".to_string(), 0, 24, 0, 1),
            ("人/を>噛む".to_string(), 6, 24, 1, 1),
        ];
        assert_eq!(tantivy_tokens(&mut from_code, DOCUMENTS[0]), expected);
        for text in DOCUMENTS {
            assert_eq!(
                tantivy_tokens(&mut from_file, text),
                tantivy_tokens(&mut from_code, text),
                "{text}"
            );
        }
    }

    /// `QueryParser` makes a phrase of a text that gives two pairs or more, which a
    /// field of pairs without positions refuses: a query of pairs is made of a
    /// `TermQuery` for each pair.
    #[test]
    #[cfg(feature = "embed-dependency-ipadic")]
    fn test_query_parser_on_pairs() {
        use tantivy::query::{QueryParser, QueryParserError};

        let mut schema_builder = Schema::builder();
        let pairs_a = schema_builder.add_text_field("pairs_a", pair_field_options("pairs_a"));
        let index = Index::create_in_ram(schema_builder.build());
        index.tokenizers().register(
            "pairs_a",
            super::with_dependency::pair_tokenizer("ipadic", PairForm::Word),
        );
        let query_parser = QueryParser::for_index(&index, vec![pairs_a]);

        // 治す薬 has one pair, 治す>薬, and gives a term.
        let one_pair = query_parser.parse_query("治す薬").unwrap();
        assert!(
            format!("{one_pair:?}").contains("TermQuery"),
            "{one_pair:?}"
        );
        // 頭痛を治す薬 has two, 頭痛>治す and 治す>薬, and gives a phrase.
        assert!(
            matches!(
                query_parser.parse_query("頭痛を治す薬"),
                Err(QueryParserError::FieldDoesNotHavePositionsIndexed(_))
            ),
            "a phrase of pairs on a field without positions"
        );
    }

    /// Without `japanese_dependency` before it, `japanese_dependency_pair` returns an
    /// error for a text that has a token, and `LinderaTokenizer` panics on it.
    #[test]
    #[should_panic(expected = "has no dependency")]
    fn test_pairs_without_dependency_panics() {
        let mut tokenizer = lindera_tokenizer("ipadic");
        tokenizer.append_token_filter(BoxTokenFilter::from(
            JapaneseDependencyPairTokenFilter::new(PairForm::Word),
        ));
        tantivy_tokens(&mut tokenizer, DOCUMENTS[0]);
    }

    /// In an index, a field of pairs without `japanese_dependency` takes the
    /// document, and the commit fails: the thread that indexes it panics.
    #[test]
    fn test_pairs_without_dependency_in_index() {
        let mut tokenizer = lindera_tokenizer("ipadic");
        tokenizer.append_token_filter(BoxTokenFilter::from(
            JapaneseDependencyPairTokenFilter::new(PairForm::Word),
        ));
        let mut schema_builder = Schema::builder();
        let pairs_a = schema_builder.add_text_field("pairs_a", pair_field_options("pairs_a"));
        let index = Index::create_in_ram(schema_builder.build());
        index.tokenizers().register("pairs_a", tokenizer);

        let mut index_writer = index.writer_with_num_threads(1, 50_000_000).unwrap();
        assert!(
            index_writer
                .add_document(doc!(pairs_a => DOCUMENTS[0]))
                .is_ok(),
            "add_document should take the document"
        );
        let error = index_writer
            .commit()
            .expect_err("commit should fail when the tokenizer panics");
        assert!(
            error.to_string().contains("An error occurred in a thread"),
            "{error}"
        );
    }
}
