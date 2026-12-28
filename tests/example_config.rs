//! Tests the tokenizer of `examples/lindera.yml`: its tokens, and what a search finds with it.
//!
//! `examples/lindera.yml` and the files of `resources/shared/` are the same in lindera-sqlite
//! and lindera-duckdb, whose tests read them too. Change them in all three.

#![cfg(feature = "embed-ipadic")]

use std::fs;
use std::path::PathBuf;

use lindera_tantivy::tokenizer::LinderaTokenizer;
use tantivy::collector::DocSetCollector;
use tantivy::query::QueryParser;
use tantivy::schema::{Field, IndexRecordOption, Schema, TextFieldIndexing, TextOptions};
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

/// Reads the rows of a file of `resources/shared/`, which has `N` columns, without its header.
///
/// # Panics
///
/// Panics when the file has no rows, or when a line does not have `N` columns, so that a test
/// does not pass on a file that it cannot read.
fn shared_rows<const N: usize>(file_name: &str) -> Vec<[String; N]> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("shared")
        .join(file_name);
    let content = fs::read_to_string(&path).expect("the shared file should be readable");
    let rows: Vec<[String; N]> = content
        .lines()
        .skip(1)
        .map(|line| {
            let columns: Vec<_> = line.split('\t').map(str::to_owned).collect();
            columns
                .try_into()
                .unwrap_or_else(|_| panic!("{file_name}: not {N} columns: {line:?}"))
        })
        .collect();
    assert!(!rows.is_empty(), "{file_name} has no rows");
    rows
}

/// Makes an index of `texts` in the field `body`, with the tokenizer of `examples/lindera.yml`.
///
/// The ID of each document is the index of its text in `texts`.
fn index_texts<'a>(texts: impl IntoIterator<Item = &'a str>) -> tantivy::Result<(Index, Field)> {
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

    // One thread makes one segment, with the documents in their order.
    let mut index_writer = index.writer_with_num_threads(1, 50_000_000)?;
    for text in texts {
        index_writer.add_document(doc!(body => text))?;
    }
    index_writer.commit()?;
    Ok((index, body))
}

/// Returns the IDs of the documents that have all the words of `query_str`, in their order.
fn search_all_words(index: &Index, body: Field, query_str: &str) -> tantivy::Result<Vec<u32>> {
    let mut query_parser = QueryParser::for_index(index, vec![body]);
    query_parser.set_conjunction_by_default();
    let query = query_parser.parse_query(query_str)?;
    let mut doc_ids: Vec<_> = index
        .reader()?
        .searcher()
        .search(&query, &DocSetCollector)?
        .into_iter()
        .map(|address| address.doc_id)
        .collect();
    doc_ids.sort_unstable();
    Ok(doc_ids)
}

#[test]
fn test_shared_texts_give_their_tokens() {
    let mut tokenizer = example_tokenizer();
    // Collect every mismatch, so that a failure shows all the texts that it concerns.
    let mismatches: Vec<_> = shared_rows("tokens.tsv")
        .iter()
        .filter_map(|[text, tokens, note]| {
            let texts = token_texts(&mut tokenizer, text);
            let expected: Vec<_> = tokens.split_whitespace().collect();
            (texts != expected).then(|| format!("{text}: {texts:?}, not {expected:?} ({note})"))
        })
        .collect();
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

#[test]
fn test_shared_queries_find_their_documents() -> tantivy::Result<()> {
    let documents = shared_rows("documents.tsv");
    let (index, body) = index_texts(documents.iter().map(|[_, text]| text.as_str()))?;

    let mut mismatches = Vec::new();
    for [query, expected, note] in shared_rows("queries.tsv") {
        // In quotation marks, a symbol of a word is not one of the syntax of the query.
        let words: Vec<_> = query
            .split_whitespace()
            .map(|word| format!("\"{word}\""))
            .collect();
        let found: Vec<_> = search_all_words(&index, body, &words.join(" "))?
            .into_iter()
            .map(|doc_id| documents[doc_id as usize][0].as_str())
            .collect();
        let expected: Vec<_> = expected.split_whitespace().collect();
        if found != expected {
            mismatches.push(format!("{query}: {found:?}, not {expected:?} ({note})"));
        }
    }
    assert!(mismatches.is_empty(), "{mismatches:#?}");
    Ok(())
}

#[test]
fn test_number_is_found_in_either_form() -> tantivy::Result<()> {
    let (index, body) = index_texts([
        "鉛筆を三十五本買う",
        "鉛筆を35本買う",
        "鉛筆を三本買う",
        "35人が本を読む",
    ])?;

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
        let doc_ids = search_all_words(&index, body, query_str)?;
        if doc_ids != expected {
            mismatches.push(format!("{query_str}: {doc_ids:?}, not {expected:?}"));
        }
    }
    assert!(mismatches.is_empty(), "{mismatches:#?}");
    Ok(())
}
