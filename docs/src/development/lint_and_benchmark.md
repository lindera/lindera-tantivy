# Lint and Benchmark

## Format

```shell
make format
```

`make format` runs `cargo fmt`. CI checks the format with `cargo fmt --all -- --check`, and that of `eval/` and `examples/wikinews/` with `cargo fmt --manifest-path <its Cargo.toml> -- --check`: the format of the root does not reach them, as they are projects of their own.

## Lint

```shell
make lint
make lint-eval
make lint-wikinews
```

`make lint` runs `cargo clippy --all-targets --all-features -- -D warnings`, which fails on any warning. It has all the features because the tests and the examples of a dictionary are behind its feature, and clippy does not see them without it. Its first run downloads every dictionary, 1.9 GB in all.

`make lint-eval` and `make lint-wikinews` do the same for `eval/` and `examples/wikinews/`, which `make lint` does not reach.

CI runs the three, and sets `DOCS_RS` for `make lint`. With it, the build scripts of Lindera make [dummy dictionaries](https://lindera.github.io/lindera/getting_started/environment_variables.html#docs_rs) and download none, and clippy does not read the dictionaries.

## API documentation

```shell
make check-docs
```

`make check-docs` builds the API documentation with rustdoc, which fails on any warning, such as a link to an item that does not exist: first the public items only, as docs.rs does, and then the private items too. CI runs it.

## Benchmark

```shell
make bench
```

`make bench` runs `cargo bench --features=embed-ipadic`: the benchmark `indexing/bench-indexing` of [Criterion](https://github.com/bheisler/criterion.rs), in `benches/bench.rs`, adds 1,000 documents of a Japanese text to an index in memory with a tokenizer of IPADIC, and commits them, in each iteration; Criterion takes 100 samples of it. Criterion writes its report to `target/criterion/`, and compares each run with the one before.
