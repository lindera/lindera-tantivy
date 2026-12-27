# 設定ファイル

Lindera の設定ファイルは YAML で書き、トークナイザーの辞書、モード、ユーザー辞書、フィルターを指定します。`LinderaTokenizer::from_file` は、このファイルからトークナイザーを作ります。書式は [Lindera の設定](https://lindera.github.io/lindera/lindera-analysis/configuration.html)のページに、フィルターとその引数の一覧は [Lindera のフィルター](https://lindera.github.io/lindera/lindera-analysis/filters.html)のページにあります。

## 例

[`examples/lindera.yml`](https://github.com/lindera/lindera-tantivy/blob/main/examples/lindera.yml) は、文字の幅や大文字と小文字の違いを問わずに一致させる、検索向けの IPADIC のトークナイザーを作ります。

```yaml
{{#include ../../../../examples/lindera.yml}}
```

文字フィルターは、Segmenter が読む前のテキストを、書いた順に変えます。

- `unicode_normalize` の `nfkc` は、全角の英数字を半角に、半角のかなを全角にします。ＴＯＫＹＯ は TOKYO になります。
- `japanese_iteration_mark` は、漢字の踊り字（々）と、かなの踊り字（ゝ、ゞ、ヽ、ヾ）を、繰り返す文字に置き換えます。
- `mapping` は文字列を置き換えます。ここでは「リンデラ」を Lindera にします。

トークンフィルターは、Segmenter が作ったトークンを、書いた順に変えます。

- `japanese_compound_word` は、指定した品詞のトークンが続くとき、1 つのトークンにまとめて `名詞,数` の品詞を付けます。IPADIC は漢数字を 1 文字ずつのトークンにするので、ここではそれを 1 つの数にまとめます。助数詞とまとめた数は `japanese_number` が書き換えないので、助数詞は別のトークンのまま残します。
- `japanese_number` は、トークンのすべての文字が数を表すとき、漢数字をアラビア数字に書き換えます。三十五 は 35 になります。一つ や 十二月 のように、数を含む辞書の単語はそのまま残るので、12月 で検索しても 十二月 は見つかりません。
- `japanese_stop_tags` は、指定した品詞のトークンを捨てます。助詞、助動詞、記号などです。
- `japanese_katakana_stem` は、`min` 文字より長いカタカナのトークン（ここでは 4 文字以上）の末尾の長音記号を取ります。コンピューター は コンピュータ になります。
- `remove_diacritical_mark` は、ラテン文字のダイアクリティカルマークを取ります。`japanese: false` なので、かなの濁点と半濁点は残します。
- `lowercase` は、ラテン文字を小文字にします。TOKYO は tokyo になります。

そのため、三十五本 も 35本 も、続いて並ぶ 35 と 本 の 2 つのトークンになります。どちらを含むテキストも、三十五本、35本、35 だけ、空白を入れた `35 本`（`QueryParser` は 2 つの語として扱います）のどれでも見つかります。助数詞も索引の語になるので、書籍を指す 本 で検索しても 三十五本 が見つかります。

`japanese_number` は、数の意味までは見ません。2、3 日を表す 二三日 は 23 と 日 に、「単位は万円」のように数の付かない単位は 10000 と 円 になります。検索語の 十分 は 10 と 分 になるので、十分 が辞書の単語になる「十分な」は見つかりません。数を書かれたとおりに残すには、`japanese_number` を外します。

## プログラム

[`examples/tokenize_with_config.rs`](https://github.com/lindera/lindera-tantivy/blob/main/examples/tokenize_with_config.rs) は、[クイックスタート](quickstart.md)のプログラムのトークナイザーをファイルから作り、全角の検索語 ＴＯＫＹＯ で検索します。

```rust
{{#include ../../../../examples/tokenize_with_config.rs}}
```

```shell
cargo run --example tokenize_with_config --features embed-ipadic
```

```text
Query String: ＴＯＫＹＯ
Parsed Query: BooleanQuery { subqueries: [(Should, TermQuery(Term(field=1, type=Str, "tokyo"))), (Should, TermQuery(Term(field=2, type=Str, "tokyo")))], minimum_number_should_match: 1 }
Search Result:
{"body":["東京国際空港（とうきょうこくさいくうこう、英語: Tokyo International Airport）は、東京都大田区にある日本最大の空港。通称は羽田空港（はねだくうこう、英語: Haneda Airport）であり、単に「羽田」と呼ばれる場合もある。空港コードはHND。"],"id":["2"],"title":["東京国際空港"]}
```

`QueryParser` は検索語をフィールドのトークナイザーで分かち書きするので、ＴＯＫＹＯ は `title`（field 1）と `body`（field 2）に対する語 tokyo になります。東京国際空港の記事は本文に Tokyo を含み、索引に入るときに同じフィルターで tokyo になっています。ファイルが `embedded://ipadic` を指定しているので、このプログラムには feature `embed-ipadic` が必要です。

## ユーザー辞書

ユーザー辞書は、辞書にない単語を追加します。`segmenter` の下に、パスと書式の種類を書きます。`examples/lindera.yml` では、その場所にコメントとして書いてあります。書式は [Lindera のユーザー辞書](https://lindera.github.io/lindera/concepts/user_dictionary.html)のページにあります。
