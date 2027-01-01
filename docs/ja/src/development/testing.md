# テスト

## テストの実行

```shell
make test
```

`make test` は、feature の組を 1 つずつ替えて、`cargo test --all-targets` を 4 回流します。1 つのバイナリにすべての辞書は入らないからです。辞書を合わせると約 4.4 GB になり、x86-64 の Linux ではリンクが「relocation R_X86_64_PC32 out of range」で失敗します。続けて `cargo test --doc` を流し、API ドキュメントの例をコンパイルします。`--all-targets` は、これらの例を含みません。

| 組 | feature |
| --- | --- |
| 1 | `embed-ipadic`、`embed-unidic`、`embed-ko-dic`、`embed-cc-cedict`、`embed-sudachidict`、`embed-jumandic`、`embed-jieba`、`embed-dependency-ipadic`、`embed-dependency-unidic` |
| 2 | `embed-ipadic-neologd` |
| 3 | `embed-unidic-cwj`、`embed-dependency-unidic-cwj` |
| 4 | `embed-unidic-csj`、`embed-dependency-unidic-csj` |

最も大きい IPADIC NEologd、UniDic CWJ、UniDic CSJ は、それぞれ専用の組に、その辞書用の係り受け解析のモデルと一緒に入れています。`--all-targets` は例とベンチマークもビルドするので、それらを壊す API の変更はテストで失敗します。

1 つのテストを、必要な feature で流すときは次のようにします。

```shell
cargo test --test dependency_pairs --features embed-ipadic,embed-dependency-ipadic
```

## テストが確かめること

| ファイル | 確かめること |
| --- | --- |
| `src/tokenizer.rs` | 各辞書でのテキストのトークン（テキスト、オフセット、位置）。フィルター `japanese_dependency` を各モデルで、設定ファイルからも確かめます。各テストはその辞書の feature が必要で、feature がないときは除かれます |
| `src/stream.rs` | フィルターがまとめたトークン、その後ろのトークン、断片を伴う複合語の位置。捨てたトークンの跡の間隔が残ること |
| `tests/dependency_pairs.rs` | IPADIC と UniDic での索引のペアのフィールド、`tests/fixtures/japanese_dependency_pair.yml` から作ったペアのトークナイザー、ペアのフィールドに対する `QueryParser`、`japanese_dependency` がないときの panic と、それによる `commit` のエラー |
| `tests/example_config.rs` | `examples/lindera.yml` のトークナイザー。[共通のファイル](#lindera-sqlite-と-lindera-duckdb-との共通のファイル)にあるテキストのトークンと、クエリで見つかる文書。Tantivy での位置によって決まる、三十五本 と 35本 を見つけるフレーズ |
| `tests/config_file_env.rs` | `LINDERA_CONFIG_FILE` を使う `LinderaTokenizer::new`。プロセスの環境変数を変えるので、別のファイルにしています。Cargo は `tests/` のファイルごとに別の実行ファイルをビルドします |

辞書が必要なテストは、例と同じく `#[cfg(feature = "...")]` の中にあり、どの feature の組でもすべてのターゲットをビルドできます。

## lindera-sqlite と lindera-duckdb との共通のファイル

lindera-tantivy、[lindera-sqlite](https://github.com/lindera/lindera-sqlite)、[lindera-duckdb](https://github.com/lindera/lindera-duckdb) は、IPADIC 用の同じ設定を持ち、同じテキスト、文書、クエリでテストします。結果が違えば、エンジンの違いか不具合です。

| ファイル | 内容 |
| --- | --- |
| `examples/lindera.yml` | 設定。ほかの 2 つでは `resources/lindera.yml` |
| `resources/shared/tokens.tsv` | テキストと、そのトークン |
| `resources/shared/documents.tsv` | 検索する文書 |
| `resources/shared/queries.tsv` | クエリと、そのすべての語を含む文書 |

`tests/example_config.rs` は 4 つのファイルを、`examples/tokenize_with_config.rs` は設定と文書を読みます。位置、フレーズ、スコアはエンジンによって違うので、これらのファイルには入れていません。

これらのファイルは、1 バイトも違わないように、3 つのリポジトリで一緒に変えます。次のコマンドは lindera-duckdb のファイルと比べ、同じなら何も表示しません。

```shell
curl -fsSL https://raw.githubusercontent.com/lindera/lindera-duckdb/main/resources/lindera.yml | cmp - examples/lindera.yml
for file in tokens documents queries; do
  curl -fsSL "https://raw.githubusercontent.com/lindera/lindera-duckdb/main/resources/shared/$file.tsv" | cmp - "resources/shared/$file.tsv"
done
```

## CI

ワークフロー `regression.yml` は、pull request ごとと、`main` への push ごとに流れます。

| ジョブ | 流すもの |
| --- | --- |
| Format | `cargo fmt --all -- --check` |
| Lint | `make lint` と `make check-docs`（[lint](lint_and_benchmark.md#lint)を参照） |
| Test | Linux、macOS、Windows のそれぞれ x86_64 と ARM64 で、stable の toolchain による `cargo test --features embed-ipadic,embed-dependency-ipadic`。ARM64 の Windows では、テストをビルドするだけで流しません（`--no-run`） |
| Test eval | `eval/` の format の検査、clippy、テスト |
| Test wikinews | `examples/wikinews/` の format の検査、clippy、テスト。何もダウンロードしないように、feature `embedded` で流します |

pull request では、Test eval と Test wikinews は、pull request がそのディレクトリ、`Cargo.toml`、`src/`、`Makefile`、`regression.yml` を変えたときだけ流れます。candle と Parquet があるので、ビルドに数分かかるからです。`main` では push のたびに流れます。

ワークフロー `periodic.yml` は毎週日曜に流れます。Test を、stable と beta の toolchain ではすべてのプラットフォームで、nightly では x86_64 の Linux だけで流し、Test eval と Test wikinews も、clippy を除いて毎回流します。リポジトリには `Cargo.lock` がないので、依存は Dependabot の pull request なしに、各 `Cargo.toml` の要求の範囲で変わることがあります。この実行で、ビルドを壊すそうした変化を 1 週間以内に見つけます。

`deploy-docs.yml` は、このドキュメントの本をビルドします（[ドキュメント](documentation.md)を参照）。

## eval/ と examples/wikinews/ のテスト

```shell
cargo test --manifest-path eval/Cargo.toml
cargo test --manifest-path examples/wikinews/Cargo.toml --features embedded
```

それぞれ独立した Cargo のプロジェクトで、専用の `target/` を持つので、最初の実行ではすべての依存をビルドします。
