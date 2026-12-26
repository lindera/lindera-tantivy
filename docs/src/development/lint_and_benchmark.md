# Lint and Benchmark

## Format

```shell
make format
```

`make format` runs `cargo fmt`. CI checks the format with `cargo fmt --all -- --check`, and that of `eval/` and `examples/wikinews/` with `cargo fmt --manifest-path <its Cargo.toml> -- --check`: the format of the root does not reach them, as they are projects of their own.

## Lint

```shell
make lint
```

`make lint` runs `cargo clippy --all-targets --all-features -- -D warnings`, which fails on any warning. With all the features, its first run builds every dictionary, which takes long.

## Benchmark

```shell
make bench
```

`make bench` runs `cargo bench --features=embed-ipadic`: the benchmark `indexing/bench-indexing` of [Criterion](https://github.com/bheisler/criterion.rs), in `benches/bench.rs`, adds 1,000 documents of a Japanese text to an index in memory with a tokenizer of IPADIC, and commits them, in each iteration; Criterion takes 100 samples of it. Criterion writes its report to `target/criterion/`, and compares each run with the one before.
