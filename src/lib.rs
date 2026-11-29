//! Lindera tokenizer for Tantivy
//!
//! This crate provides a [Lindera](https://github.com/lindera/lindera) tokenizer implementation
//! for [Tantivy](https://github.com/tantivy-search/tantivy), a full-text search engine library.
//!
//! Lindera is a morphological analysis library that supports multiple languages including
//! Japanese, Korean, and Chinese. This integration allows you to use Lindera's tokenization
//! capabilities within Tantivy's indexing and search pipeline.
//!
//! # Features
//!
//! Each feature turns on the feature of the same name of Lindera.
//!
//! This crate supports multiple embedded dictionaries through feature flags:
//!
//! - `embed-ipadic` - Japanese dictionary (IPADIC)
//! - `embed-ipadic-neologd` - Japanese dictionary (IPADIC NEologd)
//! - `embed-unidic` - Japanese dictionary (UniDic)
//! - `embed-unidic-cwj` - Japanese dictionary (UniDic CWJ)
//! - `embed-unidic-csj` - Japanese dictionary (UniDic CSJ)
//! - `embed-sudachidict` - Japanese dictionary (SudachiDict)
//! - `embed-jumandic` - Japanese dictionary (JUMAN dictionary)
//! - `embed-ko-dic` - Korean dictionary (ko-dic)
//! - `embed-cc-cedict` - Chinese dictionary (CC-CEDICT)
//! - `embed-jieba` - Chinese dictionary (Jieba)
//!
//! By default, no dictionaries are included to keep the binary size small. The
//! dictionaries differ much in size: UniDic CWJ and UniDic CSJ are about 1.3 GB each when
//! embedded, and IPADIC NEologd about 700 MB. One binary cannot embed all of them: on
//! x86-64 Linux, a binary with all ten fails to link, with
//! `relocation R_X86_64_PC32 out of range`.
//!
//! The token filter `japanese_dependency` of Lindera, which analyzes the dependencies
//! between bunsetsu, comes with these features:
//!
//! - `dependency` - the token filter, with the model given as a file
//! - `embed-dependency-ipadic`, `embed-dependency-unidic`, `embed-dependency-unidic-cwj`,
//!   `embed-dependency-unidic-csj` - the token filter, with the model for the dictionary
//!   embedded (`model: "embedded://ipadic"` and so on)
//!
//! The result of the analysis is not indexed. The filter adds, removes and rewrites no
//! token, and a Tantivy token holds only the text, the offsets and the position, so an
//! index gets the same terms with the filter as without it, and the analysis takes time.
//! The features let [`LinderaTokenizer::from_file`](tokenizer::LinderaTokenizer::from_file)
//! load a Lindera configuration file that names the filter, which Lindera rejects without
//! them.
//!
//! # Examples
//!
//! ## Basic usage with IPADIC
//!
//! ```toml
//! [dependencies]
//! lindera = "7.1.0"
//! lindera-tantivy = { version = "7.1.0", features = ["embed-ipadic"] }
//! tantivy = "0.27"
//! ```
//!
//! ```rust,ignore
//! use tantivy::{
//!     collector::TopDocs,
//!     doc,
//!     query::QueryParser,
//!     schema::{IndexRecordOption, Schema, TextFieldIndexing, TextOptions},
//!     Index,
//! };
//! use lindera::dictionary::load_dictionary;
//! use lindera::mode::Mode;
//! use lindera::segmenter::Segmenter;
//! use lindera_tantivy::tokenizer::LinderaTokenizer;
//!
//! # fn main() -> tantivy::Result<()> {
//! // Create schema
//! let mut schema_builder = Schema::builder();
//! let title = schema_builder.add_text_field(
//!     "title",
//!     TextOptions::default()
//!         .set_indexing_options(
//!             TextFieldIndexing::default()
//!                 .set_tokenizer("lang_ja")
//!                 .set_index_option(IndexRecordOption::WithFreqsAndPositions),
//!         )
//!         .set_stored(),
//! );
//! let schema = schema_builder.build();
//!
//! // Create index
//! let index = Index::create_in_ram(schema.clone());
//!
//! // Create tokenizer with IPADIC
//! let mode = Mode::Normal;
//! let dictionary = load_dictionary("embedded://ipadic")?;
//! let segmenter = Segmenter::new(mode, dictionary, None);
//! let tokenizer = LinderaTokenizer::from_segmenter(segmenter);
//!
//! // Register tokenizer
//! index.tokenizers().register("lang_ja", tokenizer);
//!
//! // Index documents
//! let mut index_writer = index.writer(50_000_000)?;
//! index_writer.add_document(doc!(title => "東京国際空港"))?;
//! index_writer.commit()?;
//!
//! // Search
//! let reader = index.reader()?;
//! let searcher = reader.searcher();
//! let query_parser = QueryParser::for_index(&index, vec![title]);
//! let query = query_parser.parse_query("東京")?;
//! let top_docs = searcher.search(&query, &TopDocs::with_limit(10).order_by_score())?;
//! # Ok(())
//! # }
//! ```
//!
//! ## Configuration from YAML file
//!
//! You can also configure the tokenizer using a YAML configuration file:
//!
//! ```rust,no_run
//! use std::path::Path;
//! use lindera_tantivy::tokenizer::LinderaTokenizer;
//!
//! # fn main() -> tantivy::Result<()> {
//! let config_path = Path::new("lindera.yml");
//! let tokenizer = LinderaTokenizer::from_file(config_path)?;
//! # Ok(())
//! # }
//! ```

pub mod stream;
pub mod tokenizer;
