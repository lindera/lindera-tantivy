use std::path::PathBuf;

fn main() -> tantivy::Result<()> {
    use tantivy::collector::TopDocs;
    use tantivy::query::QueryParser;
    use tantivy::schema::{IndexRecordOption, Schema, TextFieldIndexing, TextOptions};
    use tantivy::{Document, Index, TantivyDocument, doc};

    use lindera_tantivy::tokenizer::LinderaTokenizer;

    // create schema builder
    let mut schema_builder = Schema::builder();

    // add id field
    let id = schema_builder.add_text_field(
        "id",
        TextOptions::default()
            .set_indexing_options(
                TextFieldIndexing::default()
                    .set_tokenizer("raw")
                    .set_index_option(IndexRecordOption::Basic),
            )
            .set_stored(),
    );

    // add text field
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

    // build schema
    let schema = schema_builder.build();

    // create index on memory
    let index = Index::create_in_ram(schema.clone());

    // Build tokenizer with config file
    let config_file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("./examples")
        .join("lindera.yml");
    let tokenizer = LinderaTokenizer::from_file(config_file.as_path())?;

    // register Lindera tokenizer
    index.tokenizers().register("lang_ja", tokenizer);

    // create index writer, with one thread to keep the documents in their order
    let mut index_writer = index.writer_with_num_threads(1, 50_000_000)?;

    // add documents, an ID and a text to a line, after the names of the columns
    let documents_file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("shared")
        .join("documents.tsv");
    for line in std::fs::read_to_string(documents_file)?.lines().skip(1) {
        if let Some((document_id, document_text)) = line.split_once('\t') {
            index_writer.add_document(doc!(id => document_id, text => document_text))?;
        }
    }

    // commit
    index_writer.commit()?;

    // create reader
    let reader = index.reader()?;

    // create searcher
    let searcher = reader.searcher();

    // create query parser
    let query_parser = QueryParser::for_index(&index, vec![text]);

    for query_str in ["東京 限定", "35本", "lindera"] {
        // parse query
        let query = query_parser.parse_query(query_str)?;
        println!("Query String: {query_str}");
        println!("Parsed Query: {query:?}");

        // search
        let top_docs = searcher.search(&query, &TopDocs::with_limit(10).order_by_score())?;
        println!("Search Result:");
        for (_, doc_address) in top_docs {
            let retrieved_doc: TantivyDocument = searcher.doc(doc_address)?;
            println!("{}", retrieved_doc.to_json(&schema));
        }
    }

    Ok(())
}
