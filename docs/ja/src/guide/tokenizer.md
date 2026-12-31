# トークナイザー

[`LinderaTokenizer`](https://docs.rs/lindera-tantivy/latest/lindera_tantivy/tokenizer/struct.LinderaTokenizer.html) は次の 3 つのどれかの方法で作り、名前を付けて索引に登録します。テキストのフィールドは、その名前でトークナイザーを指定します。

| 作るもと | メソッド | 例 |
| --- | --- | --- |
| コードで作る Lindera の `Segmenter` | [`from_segmenter`](https://docs.rs/lindera-tantivy/latest/lindera_tantivy/tokenizer/struct.LinderaTokenizer.html#method.from_segmenter) | [クイックスタート](quickstart.md) |
| Lindera の設定ファイル | [`from_file`](https://docs.rs/lindera-tantivy/latest/lindera_tantivy/tokenizer/struct.LinderaTokenizer.html#method.from_file) | [設定ファイル](configuration.md) |
| 環境変数 `LINDERA_CONFIG_FILE` が指す設定ファイル | [`new`](https://docs.rs/lindera-tantivy/latest/lindera_tantivy/tokenizer/struct.LinderaTokenizer.html#method.new) | 下を参照 |

`from_file` と `new` は、ファイルを読めないとき、YAML でないとき、Lindera が設定を受け付けないとき（バイナリにない辞書を指定したときなど）にエラーを返します。`from_segmenter` は失敗しません。辞書のエラーは、`Segmenter` に渡す辞書を読み込む Lindera の `load_dictionary` が返します。

## コードで作る

`from_segmenter` は `Segmenter` を受け取ります。`Segmenter` は、辞書、モード、ユーザー辞書（あれば）を持ちます。

- 辞書は Lindera の `load_dictionary` で読み込みます。バイナリに組み込んだ辞書は `embedded://<名前>` で、そうでない辞書はディレクトリのパスで指定します（[インストール](installation.md)を参照）。
- モードは `Mode::Normal` か `Mode::Decompose` です。`Mode::Decompose` は長い単語にコストを足し、長い複合語を短い単語に分けます。詳しくは [Lindera の Segmenter](https://lindera.github.io/lindera/lindera/segmenter.html) のページにあります。
- [ユーザー辞書](https://lindera.github.io/lindera/concepts/user_dictionary.html)は、辞書に単語を追加します。

そのうえで、Lindera のフィルターをトークナイザーに追加します。フィルターは追加した順に働きます。

- [`append_character_filter`](https://docs.rs/lindera-tantivy/latest/lindera_tantivy/tokenizer/struct.LinderaTokenizer.html#method.append_character_filter) は、Segmenter が読む前のテキストを変える文字フィルターを追加します。Unicode の正規化などです。
- [`append_token_filter`](https://docs.rs/lindera-tantivy/latest/lindera_tantivy/tokenizer/struct.LinderaTokenizer.html#method.append_token_filter) は、Segmenter が作ったトークンを変えるトークンフィルターを追加します。特定の品詞のトークンを捨てるものなどです。

フィルターの一覧は、[Lindera のフィルター](https://lindera.github.io/lindera/lindera-analysis/filters.html)のページにあります。

## ファイルから作る

`from_file` は、YAML で書いた Lindera の設定ファイルを読みます。設定ファイルには、辞書、モード、ユーザー辞書、フィルターを書きます。同じファイルを読めばどのプログラムでも同じトークナイザーになるので、索引を作るプログラムと検索するプログラムで、同じコードを書かずにトークナイザーを揃えられます。例は[設定ファイル](configuration.md)にあります。

## 環境変数から作る

`new` は、環境変数 `LINDERA_CONFIG_FILE` にパスが入った設定ファイルを読みます。プログラムを変えずに設定ファイルを差し替えられます。`LINDERA_CONFIG_FILE` がないときは、変数の以前の名前 `LINDERA_CONFIG_PATH` を読み、標準エラー出力に警告を書きます。Lindera 8.0.0 では `LINDERA_CONFIG_PATH` を読まなくなります。どちらもないときは、`new` はエラーを返します。

## Tantivy のフィルターを加える

[`TextAnalyzer`](https://docs.rs/tantivy/latest/tantivy/tokenizer/struct.TextAnalyzer.html) は、トークナイザーの後ろにフィルターをつなぐ Tantivy の型です。`TextAnalyzer::builder` には、3 つのどの方法で作った `LinderaTokenizer` も渡せます。[`examples/tokenize.rs`](https://github.com/lindera/lindera-tantivy/blob/main/examples/tokenize.rs) は、トークナイザーに Lindera のトークンフィルターを 2 つ（[`JapaneseBaseFormTokenFilter`](https://docs.rs/lindera/latest/lindera/analysis/token_filter/japanese_base_form/struct.JapaneseBaseFormTokenFilter.html) と [`JapaneseStopTagsTokenFilter`](https://docs.rs/lindera/latest/lindera/analysis/token_filter/japanese_stop_tags/struct.JapaneseStopTagsTokenFilter.html)）追加し、Tantivy のフィルター [`LowerCaser`](https://docs.rs/tantivy/latest/tantivy/tokenizer/struct.LowerCaser.html) をつないだ `TextAnalyzer` を作り、テキストの各トークンを、オフセット（バイト単位）と位置とともに表示します。

```rust
{{#include ../../../../examples/tokenize.rs:example}}
```

1 つ目の引数は辞書で、ここではバイナリに組み込んだ IPADIC です。ビルド済みの辞書のディレクトリも指定でき、その場合は feature が要りません。

```shell
cargo run --example tokenize --features embed-ipadic -- embedded://ipadic
```

<!-- markdownlint-disable MD010 -->

```text
関西国際空港	0-18	0
限定	18-24	1
トートバッグ	24-42	2
```

<!-- markdownlint-enable MD010 -->

これらは名詞なので、フィルターを通しても変わりません。2 つ目の引数で、別のテキストを指定できます。

```shell
cargo run --example tokenize --features embed-ipadic -- embedded://ipadic Tantivyで東京を検索した
```

<!-- markdownlint-disable MD010 -->

```text
tantivy	0-7	0
東京	10-16	2
検索	19-25	4
する	25-28	5
```

<!-- markdownlint-enable MD010 -->

先に働くのは Lindera のフィルターです。`JapaneseBaseFormTokenFilter` は「し」を基本形の「する」に変えます。`JapaneseStopTagsTokenFilter` は助詞の「で」「を」と助動詞の「た」を捨て、その位置は空いたままになります。Tantivy のフィルターはその後に働き、`LowerCaser` が Tantivy を tantivy に変えます。Tantivy のトークンは品詞も基本形も持たないので、これらを見るフィルターは、Lindera のフィルターとして `append_token_filter` か設定ファイルで追加します。

例で指定している品詞は IPADIC のものの一部で、辞書が違えば品詞の書き方も違います。検索向けの、より長い一覧は[設定ファイル](configuration.md)にあります。

## 索引での使い方

トークナイザーは、名前を付けて登録します。クイックスタートでは次のように登録し、テキストのフィールドのオプションでその名前を指定しています。

```rust
index.tokenizers().register("lang_ja", tokenizer);
```

Tantivy は、文書を追加するときに、このトークナイザーでフィールドのテキストを分かち書きします。`QueryParser` も、そのフィールドに対する検索語を同じトークナイザーで分かち書きします。トークンから検索の条件を自分で組み立てるプログラムは、`Index::tokenizer_for_field` でフィールドのトークナイザーを取り出せます。[係り受けペアによる検索](dependency_pairs.md)がその例です。

Tantivy のトークナイザーはエラーを返せないので、Lindera がテキストに対してエラーを返すと、`LinderaTokenizer` は panic します。[トラブルシューティング](troubleshooting.md)を参照してください。
