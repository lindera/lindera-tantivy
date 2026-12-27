//! Tests what the tokenizer of `examples/lindera.yml` makes of numbers.

#![cfg(feature = "embed-ipadic")]

use std::path::PathBuf;

use lindera_tantivy::tokenizer::LinderaTokenizer;
use tantivy::collector::DocSetCollector;
use tantivy::query::QueryParser;
use tantivy::schema::{IndexRecordOption, Schema, TextFieldIndexing, TextOptions};
use tantivy::{Index, doc};
use tantivy_tokenizer_api::{TokenStream, Tokenizer};

/// Builds the tokenizer that `examples/lindera.yml` configures.
fn example_tokenizer() -> LinderaTokenizer {
    let config_file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join("lindera.yml");
    LinderaTokenizer::from_file(&config_file).expect("examples/lindera.yml should be valid")
}

/// Collects the texts of the tokens that `tokenizer` produces for `text`.
fn token_texts(tokenizer: &mut LinderaTokenizer, text: &str) -> Vec<String> {
    let mut token_stream = tokenizer.token_stream(text);
    let mut texts = Vec::new();
    while token_stream.advance() {
        texts.push(token_stream.token().text.clone());
    }
    texts
}

#[test]
fn test_number_in_kanji_becomes_digits() {
    let cases = [
        // With a counter
        ("三本", "3本"),
        ("3本", "3本"),
        ("三十五本", "35本"),
        ("35本", "35本"),
        ("二千二十六年", "2026年"),
        ("一万円", "10000円"),
        // Without one
        ("百二十三", "123"),
        // Words of the dictionary
        ("一つ", "一つ"),
        ("十二月", "十二月"),
        // What the conversion gets wrong, as the user guide says
        ("二三日", "23日"),
        ("万円", "10000円"),
        ("十分", "10分"),
    ];

    let mut tokenizer = example_tokenizer();
    // Collect every mismatch, so that a failure shows all the texts that it concerns.
    let mismatches: Vec<_> = cases
        .iter()
        .filter_map(|(text, expected)| {
            let texts = token_texts(&mut tokenizer, text);
            (texts != [*expected]).then(|| format!("{text}: {texts:?}, not {expected:?}"))
        })
        .collect();
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

#[test]
fn test_number_with_counter_is_found_in_either_form() -> tantivy::Result<()> {
    let mut schema_builder = Schema::builder();
    let body = schema_builder.add_text_field(
        "body",
        TextOptions::default().set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer("lang_ja")
                .set_index_option(IndexRecordOption::WithFreqsAndPositions),
        ),
    );
    let index = Index::create_in_ram(schema_builder.build());
    index.tokenizers().register("lang_ja", example_tokenizer());

    let mut index_writer = index.writer_with_num_threads(1, 50_000_000)?;
    for text in ["鉛筆を三十五本買う", "鉛筆を35本買う", "鉛筆を三本買う"] {
        index_writer.add_document(doc!(body => text))?;
    }
    index_writer.commit()?;

    let searcher = index.reader()?.searcher();
    let query_parser = QueryParser::for_index(&index, vec![body]);
    for query_str in ["三十五本", "35本"] {
        let query = query_parser.parse_query(query_str)?;
        let mut doc_ids: Vec<_> = searcher
            .search(&query, &DocSetCollector)?
            .into_iter()
            .map(|address| address.doc_id)
            .collect();
        doc_ids.sort_unstable();
        // The first two documents, and not the one with 三本.
        assert_eq!(doc_ids, [0, 1], "query {query_str}");
    }
    Ok(())
}
