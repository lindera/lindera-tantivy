# Lindera tokenizer for Tantivy

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

[Lindera](https://github.com/lindera/lindera) Tokenizer for [Tantivy](https://github.com/tantivy-search/tantivy). `LinderaTokenizer` splits the text of a field into words with a dictionary of Lindera, for Japanese, Korean or Chinese, when Tantivy indexes it and when `QueryParser` parses a query for it.

## Documentation

The documentation is at <https://lindera.github.io/lindera-tantivy/>, and in Japanese at <https://lindera.github.io/lindera-tantivy/ja/>.

| Page | Contents |
| --- | --- |
| [Installation](https://lindera.github.io/lindera-tantivy/guide/installation.html) | The dependencies, and the features of the dictionaries |
| [Quick Start](https://lindera.github.io/lindera-tantivy/guide/quickstart.html) | An index of three articles, searched in Japanese |
| [Tokenizers](https://lindera.github.io/lindera-tantivy/guide/tokenizer.html) | The three ways to make a tokenizer, and the filters |
| [Configuration File](https://lindera.github.io/lindera-tantivy/guide/configuration.html) | A tokenizer from a configuration file of Lindera |
| [Other Dictionaries](https://lindera.github.io/lindera-tantivy/guide/languages.html) | UniDic, ko-dic and CC-CEDICT |
| [Search with Dependency Pairs](https://lindera.github.io/lindera-tantivy/guide/dependency_pairs.html) | The dependencies of Japanese in a search |
| [Troubleshooting](https://lindera.github.io/lindera-tantivy/guide/troubleshooting.html) | The panics, and the errors |
| [Developer Guide](https://lindera.github.io/lindera-tantivy/development/build.html) | The build, the tests, the documentation and the release of this crate |

## Usage

Add the crate with the feature of the dictionary to embed, IPADIC here:

```toml
[dependencies]
lindera = "7.4.2"
lindera-tantivy = { version = "7.4.2", features = ["embed-ipadic"] }
tantivy = "0.27.0"
```

Then register a tokenizer in the index, and name it in the options of a text field:

```rust
use lindera::dictionary::load_dictionary;
use lindera::mode::Mode;
use lindera::segmenter::Segmenter;
use lindera_tantivy::tokenizer::LinderaTokenizer;
use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::schema::{IndexRecordOption, Schema, TextFieldIndexing, TextOptions};
use tantivy::{Index, doc};

fn main() -> tantivy::Result<()> {
    let mut schema_builder = Schema::builder();
    let indexing = TextFieldIndexing::default()
        .set_tokenizer("lang_ja")
        .set_index_option(IndexRecordOption::WithFreqsAndPositions);
    let body = schema_builder.add_text_field(
        "body",
        TextOptions::default().set_indexing_options(indexing),
    );
    let index = Index::create_in_ram(schema_builder.build());

    let dictionary = load_dictionary("embedded://ipadic").unwrap();
    let segmenter = Segmenter::new(Mode::Normal, dictionary, None);
    index
        .tokenizers()
        .register("lang_ja", LinderaTokenizer::from_segmenter(segmenter));

    let mut index_writer = index.writer(50_000_000)?;
    index_writer.add_document(doc!(body => "東京国際空港は東京都大田区にある。"))?;
    index_writer.commit()?;

    let searcher = index.reader()?.searcher();
    let query = QueryParser::for_index(&index, vec![body]).parse_query("東京")?;
    let top_docs = searcher.search(&query, &TopDocs::with_limit(10).order_by_score())?;
    println!("{} document(s)", top_docs.len());

    Ok(())
}
```

The [Quick Start](https://lindera.github.io/lindera-tantivy/guide/quickstart.html) has a whole program, with its output.

## Search with dependency pairs

The token filter `japanese_dependency` of Lindera analyzes the dependencies between the bunsetsu of a Japanese text, and the token filter `japanese_dependency_pair` after it makes terms of them, such as `頭痛>治す` for 頭痛を治す. [Search with Dependency Pairs](https://lindera.github.io/lindera-tantivy/guide/dependency_pairs.html) indexes them in fields of their own, and compares five ways to query the same index, three with the words alone and two with the pairs.

### Measuring the weights

[Measuring the Weights](https://lindera.github.io/lindera-tantivy/guide/measuring_weights.html) gives how the weights of the pairs in the score were measured on JQaRA, with the program in [`eval/`](eval/src/main.rs).

## Search Wikinews in a web application

[`examples/wikinews/`](examples/wikinews/README.md) is a small web application that searches the articles of the Japanese Wikinews by keywords, by vectors, and by the hybrid of the two, with a switch that adds the dependency pairs of the query to the ranking of the keywords.

## API reference

The API reference is on docs.rs:

- [lindera-tantivy](https://docs.rs/lindera-tantivy)
- [lindera](https://docs.rs/lindera), for the types of Lindera that a program gives to the crate

## License

lindera-tantivy is released under the [MIT License](LICENSE). Each dictionary has a license of its own.
