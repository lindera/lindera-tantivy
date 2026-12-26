# ドキュメント

このドキュメントは [mdBook](https://rust-lang.github.io/mdBook/) で作っています。同じページを持つ 2 冊の本です。

| 言語 | ソース | 公開先 |
| --- | --- | --- |
| 英語 | `docs/src` | <https://lindera.github.io/lindera-tantivy/> |
| 日本語 | `docs/ja/src` | <https://lindera.github.io/lindera-tantivy/ja/> |

API リファレンスはここにはありません。docs.rs が crate の doc comment から作り、本はそこにリンクします。

## 変更の確かめ方

CI が使う版の mdBook 0.5.4 を、[リリース](https://github.com/rust-lang/mdBook/releases/tag/v0.5.4)から、または Cargo で入れます。

```shell
cargo install mdbook --version 0.5.4 --locked
```

そのうえで、本をブラウザで開きます。ページはファイルの変更に追従します。

```shell
mdbook serve docs --open
mdbook serve docs/ja --open
```

## 規則

- 同じ pull request で両方の言語を変えます。ファイル名は同じで、見出しの順も同じにします。
- 新しいページには、両方の `SUMMARY.md` に行が必要です。
- 1 つの説明は 1 か所に書きます。`README.md`、Wikinews の例の README、doc comment は、ここのページにリンクし、説明を繰り返しません。Lindera の機能は [Lindera のドキュメント](https://lindera.github.io/lindera/)に、型やメソッドは docs.rs にリンクします。
- ページのコードは `examples/` のファイルで、写しではなく `\{{#include ../../../../examples/<ファイル>}}` で差し込みます（日本語版のページは英語版より 1 つ深いので、`../` が 1 つ多くなります）。`cargo test` が例をビルドするので、ページに出るコードはビルドが通ります。CI は IPADIC が必要な例をビルドし、`make test` はすべてをビルドします。
- コマンドは実行し、その出力を貼ります。
- はじめにのページ（`README.md`）へは `index.md` でリンクします。mdBook はこのページを `index.html` として出し、`README.md` へのリンクを、存在しない `README.html` へのリンクに変えるからです。
- mdBook は、ほかのページと見出しへのリンクを検査しません。ブラウザでたどって確かめます。

## 公開

ワークフロー `deploy-docs.yml` は、`docs/`、ページが差し込む `examples/` のファイル、ワークフロー自身を変える pull request で両方の本をビルドし、何も公開しません。pull request が merge されると、`main` から本をビルドし直し、GitHub Pages に公開します。

公開には、リポジトリの設定の「Pages」で、ソースを「GitHub Actions」にしておく必要があります。

mdBook の検索は日本語の単語を見つけないので、日本語の本では検索を切っています。
