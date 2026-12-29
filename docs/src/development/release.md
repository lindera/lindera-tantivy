# Release

A version of lindera-tantivy has the number of the version of Lindera that it depends on: lindera-tantivy 7.5.0 depends on lindera 7.5.0.

## The places of the version

| File | What has the version |
| --- | --- |
| `Cargo.toml` | `version` of the package, and the requirement of `lindera` |
| `README.md` | The dependency in `Cargo.toml` that it shows |
| `docs/src/guide/installation.md`, `docs/ja/src/guide/installation.md` | The same |
| `src/lib.rs` | The same, in the documentation of the crate |
| `eval/Cargo.toml`, `examples/wikinews/Cargo.toml` | The requirement of `lindera` |
| `examples/wikinews/README.md` | The names of the archives of the dictionary and of the model that `index` downloads, which have the version of Lindera |
| `docs/src/README.md`, `docs/ja/src/README.md` | The version of Lindera without its last number, such as 7.5 |

`eval/` and `examples/wikinews/` depend on the crate by path, and are not released. `git grep -n 7.5.0`, with the version before, finds these places, except the two with 7.5 alone. Leave the version where a text says that a result was measured with it, as in [Measuring the Weights](../guide/measuring_weights.md), unless the result is measured again. Leave it too where a text says which version was the last with an old behavior, as in [Troubleshooting](../guide/troubleshooting.md).

## Make a release

1. Merge a pull request that changes the version in all these places, with the checks of the Regression workflow passed.
2. On `main`, at the commit of the release, make the tag and push it:

   ```shell
   make tag
   ```

   `make tag` reads the version of the package with `cargo metadata`, and runs `git tag v<version>` and `git push origin v<version>`.

3. The tag starts the workflow `release.yml`, which:
   1. Checks the format, and runs the tests on the six platforms of the Regression workflow, with the stable toolchain.
   2. Makes the GitHub release of the tag, with the notes that GitHub generates from the pull requests.
   3. Publishes the crate on crates.io, with the secret `CRATES_TOKEN`, unless crates.io has the version already.

docs.rs builds the API reference of the new version by itself, after the publication.

`make publish` publishes the crate from a machine, with `cargo package` and `cargo publish`, when crates.io does not have the version; the workflow makes it unneeded.
