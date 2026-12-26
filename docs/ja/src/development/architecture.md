# 構成

crate は小さく、Lindera のトークナイザーを、crate `tantivy-tokenizer-api` が定める Tantivy のトークナイザーの trait に合わせるだけです。

| ファイル | 内容 |
| --- | --- |
| `src/lib.rs` | crate のドキュメント（docs.rs が表示する feature と例）と、2 つのモジュール |
| `src/tokenizer.rs` | trait `Tokenizer` を実装する `LinderaTokenizer` と、そのユニットテスト |
| `src/stream.rs` | trait `TokenStream` を実装する `LinderaTokenStream` |

## テキストが Tantivy のトークンになるまで

`LinderaTokenizer` は、Lindera のトークナイザー `lindera::analysis::tokenizer::Tokenizer` と、使い回す Tantivy の `Token` を持ちます。Tantivy は、フィールドのテキストを索引に入れるとき、または `QueryParser` がそのフィールドへの検索語を解析するときに、テキストを渡して `token_stream` を呼びます。

1. Lindera のトークナイザーは、テキストに文字フィルターを順に適用し、Segmenter が辞書でテキストをトークンに分け、トークンフィルターを順に適用します。
2. `token_stream` は Lindera のトークンを持つ `LinderaTokenStream` を返し、`advance` がそれを 1 つずつ Tantivy に渡します。
3. `advance` は、Lindera のトークンの表層をテキストとして、テキスト中のバイトのオフセット、位置、位置の長さとともに、Tantivy の `Token` に書き込みます。

そのため、位置は Lindera が付けたものです。トークンを捨てるトークンフィルターは、残ったトークンの位置を変えず、フレーズの検索はその間隔を見ます（[係り受けペアによる検索](../guide/dependency_pairs.md#5-つの方法)を参照）。品詞や基本形のような Lindera のトークンの詳細は Tantivy に届きません。それを索引に入れたいトークンフィルターは、`japanese_base_form` のように表層に書き込みます。

## エラーが panic になる理由

Lindera のトークナイザーは `Result` を返しますが、Tantivy の trait `Tokenizer` にはエラーを返す手段がなく、`token_stream` はトークンのストリームを返します。そのため `token_stream` は結果を unwrap し、Lindera がエラーを返すと panic します。Tantivy は文書のトークナイザーを `IndexWriter` のスレッドで動かすので、panic はそのスレッドを止め、その後の `IndexWriter::commit` がエラーを返します（[トラブルシューティング](../guide/troubleshooting.md)を参照）。

## 3 つのコンストラクター

`new`、`from_file`、`from_segmenter` は、Lindera の `TokenizerBuilder::new`、`TokenizerBuilder::from_file`、`Tokenizer::new` で Lindera のトークナイザーを作り、Lindera のエラーを `TantivyError::InvalidArgument` に変えます。`append_character_filter` と `append_token_filter` は、そのトークナイザーにフィルターを追加します。辞書、フィルター、設定ファイルなど、それ以外はすべて Lindera のものです。
