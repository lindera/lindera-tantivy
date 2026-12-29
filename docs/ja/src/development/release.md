# リリース

lindera-tantivy の版の番号は、依存する Lindera の版の番号と同じです。lindera-tantivy 7.5.0 は lindera 7.5.0 に依存します。

## 版を書く場所

| ファイル | 版を持つもの |
| --- | --- |
| `Cargo.toml` | パッケージの `version` と、`lindera` の要求 |
| `README.md` | 示している `Cargo.toml` の依存 |
| `docs/src/guide/installation.md`、`docs/ja/src/guide/installation.md` | 同じ |
| `src/lib.rs` | 同じ（crate のドキュメントの中） |
| `eval/Cargo.toml`、`examples/wikinews/Cargo.toml` | `lindera` の要求 |
| `examples/wikinews/README.md` | `index` がダウンロードする辞書とモデルの配布物の名前。Lindera の版を含みます |
| `docs/src/README.md`、`docs/ja/src/README.md` | Lindera の版。7.5 のように、最後の番号を除いて書きます |

`eval/` と `examples/wikinews/` は crate にパスで依存し、リリースしません。前の版の番号で `git grep -n 7.5.0` を流すと、7.5 とだけ書いている 2 つのファイルを除き、これらの場所が見つかります。[重みの計測](../guide/measuring_weights.md)のように、結果をその版で測ったと書いている所は、測り直さない限り版を変えません。[トラブルシューティング](../guide/troubleshooting.md)のように、以前の動作がどの版までかを書いている所も変えません。

## リリースの手順

1. これらの場所の版をすべて変える pull request を、Regression のワークフローの検査が通った状態で merge します。
2. `main` のリリースの commit で、タグを作って push します。

   ```shell
   make tag
   ```

   `make tag` は `cargo metadata` でパッケージの版を読み、`git tag v<版>` と `git push origin v<版>` を流します。

3. タグがワークフロー `release.yml` を起動し、次のことを行います。
   1. format を検査し、Regression のワークフローの 6 つのプラットフォームで、stable の toolchain でテストを流します。
   2. タグの GitHub のリリースを、GitHub が pull request から作るノートとともに作ります。
   3. crates.io にその版がまだなければ、secret `CRATES_TOKEN` で crate を crates.io に公開します。

docs.rs は、公開の後に新しい版の API リファレンスを自分でビルドします。

`make publish` は、crates.io にその版がないとき、`cargo package` と `cargo publish` でマシンから crate を公開します。ワークフローがあるので、ふだんは要りません。
