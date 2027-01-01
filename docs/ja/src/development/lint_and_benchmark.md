# lint とベンチマーク

## format

```shell
make format
```

`make format` は `cargo fmt` を流します。CI は `cargo fmt --all -- --check` で format を検査し、`eval/` と `examples/wikinews/` の format は `cargo fmt --manifest-path <その Cargo.toml> -- --check` で検査します。それぞれ独立したプロジェクトなので、ルートの format の検査は及びません。

## lint

```shell
make lint
make lint-eval
make lint-wikinews
```

`make lint` は `cargo clippy --all-targets --all-features -- -D warnings` を流し、警告が 1 つでもあれば失敗します。すべての feature を有効にするのは、各辞書のテストと例がその辞書の feature で囲まれていて、feature がないと clippy の対象にならないからです。最初の実行では、すべての辞書（合わせて 1.9 GB）をダウンロードします。

`make lint-eval` と `make lint-wikinews` は、`make lint` が及ばない `eval/` と `examples/wikinews/` に同じ検査をします。

CI は 3 つとも流し、`make lint` には `DOCS_RS` を設定します。これを設定すると、Lindera のビルドスクリプトは[ダミーの辞書](https://lindera.github.io/lindera/ja/getting_started/environment_variables.html#docs_rs)を作り、何もダウンロードしません。clippy は辞書の中身を読みません。

## API ドキュメント

```shell
make check-docs
```

`make check-docs` は rustdoc で API ドキュメントをビルドし、存在しない項目へのリンクなどの警告が 1 つでもあれば失敗します。はじめに docs.rs と同じく公開の項目だけを、次に非公開の項目も含めてビルドします。CI もこれを流します。

## ベンチマーク

```shell
make bench
```

`make bench` は `cargo bench --features=embed-ipadic` を流します。`benches/bench.rs` にある [Criterion](https://github.com/bheisler/criterion.rs) のベンチマーク `indexing/bench-indexing` は、各反復で、日本語のテキストの文書 1,000 件を IPADIC のトークナイザーでメモリー上の索引に追加して commit します。Criterion はこれを 100 回標本として取ります。Criterion はレポートを `target/criterion/` に書き、各実行を前の実行と比べます。
