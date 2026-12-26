# lint とベンチマーク

## format

```shell
make format
```

`make format` は `cargo fmt` を流します。CI は `cargo fmt --all -- --check` で format を検査し、`eval/` と `examples/wikinews/` の format は `cargo fmt --manifest-path <その Cargo.toml> -- --check` で検査します。それぞれ独立したプロジェクトなので、ルートの format の検査は及びません。

## lint

```shell
make lint
```

`make lint` は `cargo clippy --all-targets --all-features -- -D warnings` を流し、警告が 1 つでもあれば失敗します。すべての feature を有効にするので、最初の実行ではすべての辞書をビルドし、時間がかかります。

## ベンチマーク

```shell
make bench
```

`make bench` は `cargo bench --features=embed-ipadic` を流します。`benches/bench.rs` にある [Criterion](https://github.com/bheisler/criterion.rs) のベンチマーク `indexing/bench-indexing` は、各反復で、日本語のテキストの文書 1,000 件を IPADIC のトークナイザーでメモリー上の索引に追加して commit します。Criterion はこれを 100 回標本として取ります。Criterion はレポートを `target/criterion/` に書き、各実行を前の実行と比べます。
