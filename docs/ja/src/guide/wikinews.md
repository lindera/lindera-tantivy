# Wikinews を検索する Web アプリ

[`examples/wikinews/`](https://github.com/lindera/lindera-tantivy/tree/main/examples/wikinews) は小さな Web アプリです。日本語版 Wikinews の記事を `LinderaTokenizer` で Tantivy の索引に入れ、ブラウザのページから検索します。検索の方法は、キーワード、ベクトル、その 2 つのハイブリッドの 3 つで、キーワードの順位付けに検索語の係り受けペアを加えるスイッチがあります。独立した Cargo のプロジェクトで、CI は Linux だけでそのテストを流します。必要な記事、辞書、モデルはプログラムがダウンロードします。[lindera-sqlite](https://github.com/lindera/lindera-sqlite/tree/main/examples/wikinews) には、SQLite での同じアプリがあります。

```shell
cargo run --release --manifest-path examples/wikinews/Cargo.toml --bin index
cargo run --release --manifest-path examples/wikinews/Cargo.toml --bin server
```

2 つのプログラムが何をするか、何をダウンロードするか、ページがどう検索するか、スイッチ「係り受け」が何を変えるかは、検索の例とともに[例の README](https://github.com/lindera/lindera-tantivy/blob/main/examples/wikinews/README.md)（英語）にあります。
