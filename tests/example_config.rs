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
    let cases: [(&str, &[&str]); 13] = [
        // With a counter
        ("三本", &["3", "本"]),
        ("3本", &["3", "本"]),
        ("三十五本", &["35", "本"]),
        ("35本", &["35", "本"]),
        ("二千二十六年", &["2026", "年"]),
        ("一万円", &["10000", "円"]),
        // Without one
        ("百二十三", &["123"]),
        // Words of the dictionary, which the same number in digits is not
        ("一つ", &["一つ"]),
        ("十二月", &["十二月"]),
        ("12月", &["12", "月"]),
        // What the conversion gets wrong, as the user guide says
        ("二三日", &["23", "日"]),
        ("万円", &["10000", "円"]),
        ("十分", &["10", "分"]),
    ];

    let mut tokenizer = example_tokenizer();
    // Collect every mismatch, so that a failure shows all the texts that it concerns.
    let mismatches: Vec<_> = cases
        .iter()
        .filter_map(|(text, expected)| {
            let texts = token_texts(&mut tokenizer, text);
            (texts != *expected).then(|| format!("{text}: {texts:?}, not {expected:?}"))
        })
        .collect();
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

#[test]
fn test_number_is_found_in_either_form() -> tantivy::Result<()> {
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
    for text in [
        "鉛筆を三十五本買う",
        "鉛筆を35本買う",
        "鉛筆を三本買う",
        "35人が本を読む",
    ] {
        index_writer.add_document(doc!(body => text))?;
    }
    index_writer.commit()?;

    let searcher = index.reader()?.searcher();
    let mut query_parser = QueryParser::for_index(&index, vec![body]);
    query_parser.set_conjunction_by_default();
    let cases: [(&str, &[u32]); 9] = [
        // A phrase: the number, and the counter at the next position
        ("三十五本", &[0, 1]),
        ("35本", &[0, 1]),
        ("\"35 本\"", &[0, 1]),
        // The word after a joined number is at the next position too
        ("三十五本買う", &[0, 1]),
        ("35本買う", &[0, 1]),
        // Two words, anywhere in the text
        ("三十五 本", &[0, 1, 3]),
        ("35 本", &[0, 1, 3]),
        // The number alone
        ("三十五", &[0, 1, 3]),
        ("35", &[0, 1, 3]),
    ];
    let mut mismatches = Vec::new();
    for (query_str, expected) in cases {
        let query = query_parser.parse_query(query_str)?;
        let mut doc_ids: Vec<_> = searcher
            .search(&query, &DocSetCollector)?
            .into_iter()
            .map(|address| address.doc_id)
            .collect();
        doc_ids.sort_unstable();
        if doc_ids != expected {
            mismatches.push(format!("{query_str}: {doc_ids:?}, not {expected:?}"));
        }
    }
    assert!(mismatches.is_empty(), "{mismatches:#?}");
    Ok(())
}
