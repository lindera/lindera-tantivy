# ビルド

## ツール

- Rust と、`rustfmt`、`clippy`。crate は edition 2024 なので、Rust 1.85 以降が必要です。CI は stable の toolchain でビルドし、週に 1 回、beta と nightly でもビルドします。
- Make（`Makefile` のターゲットに使います）と、ターゲット `tag` と `publish` が使う `jq` と `curl`。
- [mdBook](https://rust-lang.github.io/mdBook/) 0.5.4。このドキュメントにだけ使います（[ドキュメント](documentation.md)を参照）。

## crate のビルド

```shell
git clone https://github.com/lindera/lindera-tantivy.git
cd lindera-tantivy
cargo build
```

既定で有効な feature はないので、このビルドには辞書がありません。例とテストには、それぞれが指定する辞書が必要です。扱う辞書の feature を有効にします。

```shell
cargo build --features embed-ipadic,embed-dependency-ipadic
```

## ビルドに入る辞書

feature `embed-*` は Lindera の同じ feature を有効にし、Lindera の辞書の crate のビルドスクリプトが、辞書をダウンロードしてバイナリに組み込みます。辞書を入れる最初のビルドは時間がかかり、ネットワークが必要です。次のビルドからは結果を再利用します。これらのビルドは、[Lindera の環境変数](https://lindera.github.io/lindera/getting_started/environment_variables.html)で制御できます。

`Cargo.toml` は、すべての profile で、ビルドスクリプトと手続き型マクロを最大の最適化でコンパイルします（`[profile.*.build-override]` の `opt-level = 3`）。ビルドスクリプトが辞書の展開に使う crate flate2 が速くなるからです。

辞書は大きく、辞書を入れたバイナリも大きくなります。組み込んだときの大きさは、UniDic CWJ と UniDic CSJ がそれぞれ約 1.3 GB、IPADIC NEologd が約 700 MB です。1 つのバイナリにすべては入らないので、`make test` は feature を組に分けてビルドします（[テスト](testing.md)を参照）。

## ファイルの構成

| パス | 内容 |
| --- | --- |
| `src/` | crate 本体（[構成](architecture.md)を参照） |
| `tests/` | 統合テストと、`tests/fixtures/` にあるその設定ファイル |
| `examples/` | 利用者ガイドがページに差し込む例と、`lindera.yml` |
| `resources/shared/` | テストのテキスト、文書、クエリ。lindera-sqlite と lindera-duckdb にも同じものがある（[テスト](testing.md#lindera-sqlite-と-lindera-duckdb-との共通のファイル)を参照） |
| `benches/` | ベンチマーク |
| `eval/` | 係り受けペアの重みの計測。独立した Cargo のプロジェクト |
| `examples/wikinews/` | Web アプリ。独立した Cargo のプロジェクト |
| `docs/` | このドキュメント |

`eval/` と `examples/wikinews/` は独自の workspace を持ち、Parquet や candle などの依存が crate のビルドに及ばないようにしています。crate にはパスで依存し、crate のパッケージには入りません。
