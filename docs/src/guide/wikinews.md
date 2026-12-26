# Search Wikinews in a Web Application

[`examples/wikinews/`](https://github.com/lindera/lindera-tantivy/tree/main/examples/wikinews) is a small web application: it puts the articles of the Japanese Wikinews into a Tantivy index with `LinderaTokenizer`, and searches them from a page in a browser, by keywords, by vectors, and by the hybrid of the two, with a switch that adds the dependency pairs of the query to the ranking of the keywords. It is a Cargo project of its own whose tests CI runs on Linux alone, and it downloads the articles, the dictionary and the models that it needs. [lindera-sqlite](https://github.com/lindera/lindera-sqlite/tree/main/examples/wikinews) has the same application on SQLite.

```shell
cargo run --release --manifest-path examples/wikinews/Cargo.toml --bin index
cargo run --release --manifest-path examples/wikinews/Cargo.toml --bin server
```

The [README of the example](https://github.com/lindera/lindera-tantivy/blob/main/examples/wikinews/README.md) tells what the two programs do, what they download, how the page searches, and what the switch 係り受け changes, with an example query.
