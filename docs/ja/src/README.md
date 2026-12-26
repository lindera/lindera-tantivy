# lindera-tantivy

[English](https://lindera.github.io/lindera-tantivy/)

lindera-tantivy は、Rust の全文検索エンジンのライブラリ [Tantivy](https://github.com/quickwit-oss/tantivy) のトークナイザーです。日本語、韓国語、中国語の形態素解析器 [Lindera](https://github.com/lindera/lindera) でテキストを分かち書きします。型 `LinderaTokenizer` が Tantivy のトレイト `Tokenizer` を実装しているので、索引に名前を付けて登録し、テキストのフィールドからその名前で指定します。

```rust
index.tokenizers().register("lang_ja", tokenizer);
```

## 用途

Tantivy のトークナイザー `default` は、文字と数字が途切れる所でテキストを区切ります。漢字とかなも文字に含まれるので、日本語の文は句読点までが 1 つのトークンになります。日本語と中国語は単語の間に空白がなく、韓国語は助詞が単語に付くため、Tantivy のトークナイザーでは単語を見つけられません。lindera-tantivy を使うと、Lindera が見つけた単語を、フィルターで残した形と品詞のまま索引に入れられます。

Lindera のトークンフィルター `japanese_dependency` と `japanese_dependency_pair` を使えば、日本語のテキストの文節の係り受けを、単語のペアとしてフィールドに入れることもできます。手順は[係り受けペアによる検索](guide/dependency_pairs.md)にあります。

## 動作環境

| | 対応するもの |
| --- | --- |
| Tantivy | 0.27 |
| Lindera | 7.4 |
| Rust | CI でテストしている stable、beta、nightly |
| 辞書 | 日本語は IPADIC、IPADIC NEologd、UniDic、UniDic CWJ、UniDic CSJ、JUMAN、SudachiDict。韓国語は ko-dic。中国語は CC-CEDICT と Jieba。バイナリに組み込むか、ディレクトリから読み込みます |

## 読むページ

| 目的 | ページ |
| --- | --- |
| プロジェクトに crate を加える | [インストール](guide/installation.md) |
| テキストを索引に入れて検索する | [クイックスタート](guide/quickstart.md) |
| トークナイザーをコード、ファイル、環境変数から作る | [トークナイザー](guide/tokenizer.md) |
| テキストを正規化する、トークンを絞り込む | [設定ファイル](guide/configuration.md) |
| 韓国語や中国語を分かち書きする、UniDic を使う | [ほかの辞書](guide/languages.md) |
| 単語の関係で文書に順位を付ける | [係り受けペアによる検索](guide/dependency_pairs.md) |
| エラーの意味を調べる | [トラブルシューティング](guide/troubleshooting.md) |
| 型やメソッドを調べる | [API リファレンス](guide/api_reference.md) |
| crate そのものを変更する | 開発者ガイドの最初のページの[ビルド](development/build.md) |

## ライセンス

lindera-tantivy は [MIT ライセンス](https://github.com/lindera/lindera-tantivy/blob/main/LICENSE)で公開しています。辞書のライセンスは辞書ごとに異なります。
