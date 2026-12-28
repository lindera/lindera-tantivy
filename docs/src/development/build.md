# Build

## Tools

- Rust, with `rustfmt` and `clippy`. The crate is in the edition 2024, which needs Rust 1.85 or later; CI builds it with the stable toolchain, and every week with beta and nightly too.
- Make, for the targets of the `Makefile`, and `jq` and `curl`, which the targets `tag` and `publish` use.
- [mdBook](https://rust-lang.github.io/mdBook/) 0.5.4, for the documentation only (see [Documentation](documentation.md)).

## Build the crate

```shell
git clone https://github.com/lindera/lindera-tantivy.git
cd lindera-tantivy
cargo build
```

No feature is on by default, so this build has no dictionary, and the examples and the tests need one, each the dictionary that it names. Turn on the features of the dictionaries to work with:

```shell
cargo build --features embed-ipadic,embed-dependency-ipadic
```

## The dictionaries in a build

The features `embed-*` turn on those of Lindera, whose dictionary crates have build scripts: each downloads its dictionary and builds it into the binary. A first build with a dictionary takes some time and needs the network, and the next builds reuse the result. The [environment variables of Lindera](https://lindera.github.io/lindera/getting_started/environment_variables.html) control these builds.

`Cargo.toml` compiles the build scripts and the procedural macros with all the optimizations (`opt-level = 3` in `[profile.*.build-override]`), in every profile, which speeds up the crate flate2 that the build scripts unpack the dictionaries with.

A dictionary is large, and the binaries with it too: UniDic CWJ and UniDic CSJ are about 1.3 GB each when embedded, and IPADIC NEologd about 700 MB. One binary cannot embed all of them, which is why `make test` builds them in groups (see [Testing](testing.md)).

## The files

| Path | Contents |
| --- | --- |
| `src/` | The crate (see [Architecture](architecture.md)) |
| `tests/` | The integration tests, and their configuration files in `tests/fixtures/` |
| `examples/` | The examples, which the user guide puts in its pages, and `lindera.yml` |
| `resources/shared/` | The texts, the documents and the queries of the tests that lindera-sqlite and lindera-duckdb have too (see [Testing](testing.md#the-files-shared-with-lindera-sqlite-and-lindera-duckdb)) |
| `benches/` | The benchmark |
| `eval/` | The measurement of the weights of the dependency pairs, a Cargo project of its own |
| `examples/wikinews/` | The web application, a Cargo project of its own |
| `docs/` | This documentation |

`eval/` and `examples/wikinews/` have a workspace of their own, so that their dependencies, Parquet and candle among them, do not reach the builds of the crate. They depend on the crate by path, and are not in its package.
