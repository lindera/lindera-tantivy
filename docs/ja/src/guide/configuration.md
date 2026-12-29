# 設定ファイル

Lindera の設定ファイルは YAML で書き、トークナイザーの辞書、モード、ユーザー辞書、フィルターを指定します。`LinderaTokenizer::from_file` は、このファイルからトークナイザーを作ります。書式は [Lindera の設定](https://lindera.github.io/lindera/lindera-analysis/configuration.html)のページに、フィルターとその引数の一覧は [Lindera のフィルター](https://lindera.github.io/lindera/lindera-analysis/filters.html)のページにあります。

## 例

[`examples/lindera.yml`](https://github.com/lindera/lindera-tantivy/blob/main/examples/lindera.yml) は、文字の幅や大文字と小文字の違いを問わずに一致させる、検索向けの IPADIC のトークナイザーを作ります。

```yaml
{{#include ../../../../examples/lindera.yml}}
```

[lindera-sqlite](https://github.com/lindera/lindera-sqlite) と [lindera-duckdb](https://github.com/lindera/lindera-duckdb) も、同じファイルを `resources/lindera.yml` に持っています。そのため、3 つは同じテキストから同じトークンを作ります。

文字フィルターは、Segmenter が読む前のテキストを、書いた順に変えます。

- `unicode_normalize` の `nfkc` は、全角の英数字を半角に、半角のかなを全角にします。ＴＯＫＹＯ は TOKYO になります。
- `japanese_iteration_mark` は、漢字の踊り字（々）と、かなの踊り字（ゝ、ゞ、ヽ、ヾ）を、繰り返す文字に置き換えます。
- `mapping` は文字列を置き換えます。ここでは「リンデラ」を Lindera にします。

トークンフィルターは、Segmenter が作ったトークンを、書いた順に変えます。

- `japanese_compound_word` は、指定した品詞のトークンが続くとき、1 つのトークンにまとめて `名詞,数` の品詞を付けます。IPADIC は漢数字を 1 文字ずつのトークンにするので、ここではそれを 1 つの数にまとめます。助数詞とまとめた数は `japanese_number` が書き換えないので、助数詞は別のトークンのまま残します。
- `japanese_number` は、トークンのすべての文字が数を表すとき、漢数字をアラビア数字に書き換えます。三十五 は 35 になります。一つ や 十二月 のように、数を含む辞書の単語はそのまま残るので、12月 で検索しても 十二月 は見つかりません。
- `japanese_stop_tags` は、指定した品詞のトークンを捨てます。て や ので のような接続助詞を含む助詞、助動詞、句読点、括弧などです。
- `japanese_katakana_stem` は、`min` 文字より長いカタカナのトークン（ここでは 4 文字以上）の末尾の長音記号を取ります。コンピューター は コンピュータ になります。
- `remove_diacritical_mark` は、ラテン文字のダイアクリティカルマークを取ります。`japanese: false` なので、かなの濁点と半濁点は残します。
- `lowercase` は、ラテン文字を小文字にします。TOKYO は tokyo になります。
- トークンフィルターの `mapping` は、トークンの中の文字列を置き換えます。ここでは記号を取り除きます。IPADIC は ASCII の記号に「検索」のような名詞と同じ品詞を付けるので、`japanese_stop_tags` では記号だけを捨てられません。ASCII ではない記号も一覧にあるのは、（笑）。 の最後のトークン `)。` のように、両方を含むトークンがあるためです。
- `length` は、`min` 文字より短いトークンを捨てます。ここでは、`mapping` で空になったトークンを捨てます。

そのため、三十五本 も 35本 も、続いて並ぶ 35 と 本 の 2 つのトークンになります。どちらを含むテキストも、三十五本、35本、35 だけ、空白を入れた `35 本`（`QueryParser` は 2 つの語として扱います）のどれでも見つかります。助数詞も索引の語になるので、書籍を指す 本 で検索しても 三十五本 が見つかります。

`japanese_number` は、数の意味までは見ません。2、3 日を表す 二三日 は 23 と 日 に、「単位は万円」のように数の付かない単位は 10000 と 円 になります。検索語の 十分 は 10 と 分 になるので、十分 が辞書の単語になる「十分な」は見つかりません。数を書かれたとおりに残すには、`japanese_number` を外します。

`mapping` の一覧にある記号は、索引の語になりません。東京,大阪 は 東京 と 大阪 になり、これらの記号だけの検索語では何も見つからず、C++ と C# はどちらも c になります。♪ や € のように一覧にない記号は、トークンとして残ります。記号の前後の数は分かれたままなので、3.5本 は 3 と 5 と 本 に、1,200円 は 1 と 200 と 円 になります。

`lowercase` はテキストを分けた後に働き、IPADIC には Tシャツ という単語はあっても tシャツ はありません。そのため、Tシャツ は 1 つのトークン tシャツ に、tシャツ は t と シャツ になり、互いに見つかりません。

## プログラム

[`examples/tokenize_with_config.rs`](https://github.com/lindera/lindera-tantivy/blob/main/examples/tokenize_with_config.rs) は、トークナイザーをファイルから作り、[`resources/shared/documents.tsv`](https://github.com/lindera/lindera-tantivy/blob/main/resources/shared/documents.tsv) の文書を索引に入れて、東京 限定、35本、lindera の 3 つで検索します。

```rust
{{#include ../../../../examples/tokenize_with_config.rs}}
```

```shell
cargo run --example tokenize_with_config --features embed-ipadic
```

```text
Query String: 東京 限定
Parsed Query: BooleanQuery { subqueries: [(Should, TermQuery(Term(field=1, type=Str, "東京"))), (Should, TermQuery(Term(field=1, type=Str, "限定")))], minimum_number_should_match: 1 }
Search Result:
{"id":["2"],"text":["東京国際空港で限定のお土産を買った。"]}
{"id":["1"],"text":["関西国際空港限定トートバッグを買った。"]}
{"id":["3"],"text":["関西の空港から東京へ飛んだ。"]}
Query String: 35本
Parsed Query: PhraseQuery { field: Field(1), phrase_terms: [(0, Term(field=1, type=Str, "35")), (1, Term(field=1, type=Str, "本"))], slop: 0 }
Search Result:
{"id":["5"],"text":["鉛筆を三十五本買った。"]}
{"id":["6"],"text":["鉛筆を35本買った。"]}
Query String: lindera
Parsed Query: TermQuery(Term(field=1, type=Str, "lindera"))
Search Result:
{"id":["7"],"text":["Linderaを使う。"]}
```

`QueryParser` は検索語を空白で区切り、それぞれをフィールドのトークナイザーで分かち書きします。東京 限定 は 2 つの語になり、どちらかを含む文書が見つかります。両方を含む文書 2 が先頭に来ます。35本 は 1 つの検索語から 2 つのトークンができるのでフレーズになり、三十五本 も見つけます。lindera は、索引で lindera になっている Lindera を見つけます。ファイルが `embedded://ipadic` を指定しているので、このプログラムには feature `embed-ipadic` が必要です。

## ユーザー辞書

ユーザー辞書は、辞書にない単語を追加します。`segmenter` の下の `user_dictionary` に、`examples/lindera.yml` のコメントのように、ファイルのパスを書きます。相対パスは、プログラムの作業ディレクトリが基準になります。ファイルの書式は [Lindera のユーザー辞書](https://lindera.github.io/lindera/concepts/user_dictionary.html)のページにあります。

パスは文字列で書きます。バージョン 7.4.2 までのコメントにあった、`path` と `kind` を並べる書き方は無視され、標準エラーに警告が出ます。Lindera 8.0.0 ではエラーになります。
