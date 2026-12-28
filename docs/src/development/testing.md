# Testing

## Run the tests

```shell
make test
```

`make test` runs `cargo test --all-targets` four times, one group of features after another, since one binary cannot embed all the dictionaries: they add up to about 4.4 GB, and on x86-64 Linux the link fails with "relocation R_X86_64_PC32 out of range".

| Group | Features |
| --- | --- |
| 1 | `embed-ipadic`, `embed-unidic`, `embed-ko-dic`, `embed-cc-cedict`, `embed-sudachidict`, `embed-jumandic`, `embed-jieba`, `embed-dependency-ipadic`, `embed-dependency-unidic` |
| 2 | `embed-ipadic-neologd` |
| 3 | `embed-unidic-cwj`, `embed-dependency-unidic-cwj` |
| 4 | `embed-unidic-csj`, `embed-dependency-unidic-csj` |

The largest dictionaries, IPADIC NEologd, UniDic CWJ and UniDic CSJ, are each in a group of their own, with the model of the dependency parser for it. `--all-targets` builds the examples and the benchmark too, so a change of the API that breaks them fails the tests.

A single test, with the features that it needs:

```shell
cargo test --test dependency_pairs --features embed-ipadic,embed-dependency-ipadic
```

## What the tests check

| File | What it checks |
| --- | --- |
| `src/tokenizer.rs` | The tokens of a text with each dictionary: their texts, offsets and positions; the filter `japanese_dependency` with each of its models, and from a configuration file. Each test needs the feature of its dictionary, and is left out without it |
| `src/stream.rs` | The positions of the tokens that a filter joined, of those after them, and of a compound with its fragments; the gaps of dropped tokens, which stay |
| `tests/dependency_pairs.rs` | A field of pairs in an index, with IPADIC and with UniDic; the tokenizer of pairs from `tests/fixtures/japanese_dependency_pair.yml`; `QueryParser` on a field of pairs; the panic without `japanese_dependency`, and the error of `commit` that it gives |
| `tests/example_config.rs` | What `examples/lindera.yml` makes of numbers: their tokens, and the queries that find 三十五本 and 35本 in an index |
| `tests/config_file_env.rs` | `LinderaTokenizer::new` with `LINDERA_CONFIG_FILE`. It is a file of its own, as it changes the environment of the process, and Cargo builds each file of `tests/` into its own executable |

A test that needs a dictionary is in `#[cfg(feature = "...")]`, as are the examples, so that every group of features builds all the targets.

## CI

The workflow `regression.yml` runs on each pull request and each push to `main`:

| Job | What it runs |
| --- | --- |
| Format | `cargo fmt --all -- --check` |
| Test | `cargo test --features embed-ipadic,embed-dependency-ipadic` on Linux, macOS and Windows, each on x86_64 and on ARM64, with the stable toolchain. On Windows on ARM64, the tests are built and not run (`--no-run`) |
| Test eval | The format and the tests of `eval/` |
| Test wikinews | The format and the tests of `examples/wikinews/`, with the feature `embedded`, so that they download nothing |

On a pull request, Test eval and Test wikinews run only when the pull request changes their directory, `Cargo.toml`, `src/`, or `regression.yml`: their builds take minutes, for candle and Parquet. On `main`, they run on each push.

The workflow `periodic.yml` runs every Sunday: Test with the stable and beta toolchains on every platform and with nightly on Linux on x86_64 only, and Test eval and Test wikinews each time. The repository has no `Cargo.lock`, so the dependencies can change within the requirements of the files `Cargo.toml` without a pull request of Dependabot, and these runs show such a change that breaks a build within a week.

`deploy-docs.yml` builds the books of this documentation (see [Documentation](documentation.md)).

## The tests of eval/ and examples/wikinews/

```shell
cargo test --manifest-path eval/Cargo.toml
cargo test --manifest-path examples/wikinews/Cargo.toml --features embedded
```

Each is a Cargo project of its own, with its own `target/`, so the first run builds all its dependencies.
