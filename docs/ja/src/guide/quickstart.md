# クイックスタート

次のプログラム [`examples/ipadic.rs`](https://github.com/lindera/lindera-tantivy/blob/main/examples/ipadic.rs) は、空港についての 3 つの記事をメモリー上の索引に入れ、タイトルと本文を IPADIC のトークナイザーで分かち書きして、「東京」で検索します。

```rust
{{#include ../../../../examples/ipadic.rs}}
```

このプログラムは次のことを行います。

1. 3 つのフィールドからなるスキーマを作ります。`id` は、テキストを 1 つのトークンのまま残す Tantivy のトークナイザー `raw` を使います。`title` と `body` は `lang_ja` という名前のトークナイザーを使い、トークンの頻度と位置も索引に入れます。
2. バイナリに組み込んだ IPADIC の `Segmenter` を、モード `Normal` で、ユーザー辞書なしで作り、そこから `LinderaTokenizer` を作って `lang_ja` として登録します。
3. 3 つの文書を追加し、commit します。
4. `title` と `body` を対象にした `QueryParser` で検索語「東京」を解析し（検索語も `lang_ja` で分かち書きされます）、見つかった文書を順位の高い順に表示します。

関数 `main` は `#[cfg(feature = "embed-ipadic")]` の中にあり、feature がないときの `main` は何もしません。どの feature でも例をビルドできるようにするためです。IPADIC を組み込んで実行します。

```shell
cargo run --example ipadic --features embed-ipadic
```

```text
Query String: 東京
Search Result:
{"body":["東京国際空港（とうきょうこくさいくうこう、英語: Tokyo International Airport）は、東京都大田区にある日本最大の空港。通称は羽田空港（はねだくうこう、英語: Haneda Airport）であり、単に「羽田」と呼ばれる場合もある。空港コードはHND。"],"id":["2"],"title":["東京国際空港"]}
{"body":["成田国際空港（なりたこくさいくうこう、英: Narita International Airport）は、千葉県成田市南東部から芝山町北部にかけて建設された日本最大の国際拠点空港である。首都圏東部（東京の東60km）に位置している。空港コードはNRT。"],"id":["1"],"title":["成田国際空港"]}
```

東京国際空港の記事が先頭に来ます。この記事は、タイトルにも本文にも「東京」を含みます。成田の記事は本文の「東京の東60km」にだけ含み、関西の記事は含みません。Tantivy のトークナイザー `default` なら、東京国際空港のように空白も句読点もないタイトルは、1 つのトークンのまま残ります（[はじめに](../index.md#用途)の「用途」を参照）。

最初のビルドは IPADIC を組み込むので、32 コアのマシンで 1 分ほどかかります。

## 次に読むページ

- [トークナイザー](tokenizer.md): トークナイザーのほかの作り方
- [設定ファイル](configuration.md): 同じ索引を、ファイルから作ったトークナイザーで扱う例。テキストを正規化し、トークンを絞り込みます
- [ほかの辞書](languages.md): 同じプログラムを UniDic、ko-dic、CC-CEDICT で動かす例
