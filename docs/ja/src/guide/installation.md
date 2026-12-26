# インストール

lindera-tantivy は [crates.io](https://crates.io/crates/lindera-tantivy) の crate です。Lindera と Tantivy と一緒に `Cargo.toml` に加え、バイナリに組み込む辞書の feature を有効にします。

```toml
[dependencies]
lindera = "7.4.2"
lindera-tantivy = { version = "7.4.2", features = ["embed-ipadic"] }
tantivy = "0.27.0"
```

lindera-tantivy の版の番号は、依存する Lindera の版の番号と同じです。`Segmenter` のように、lindera-tantivy に渡す Lindera の型をプログラムで作るときは、lindera も同じメジャーバージョンにして、Cargo が両方に 1 つの lindera をビルドするようにします。

## feature

各 feature は、Lindera の同じ名前の feature を有効にします。既定で有効な feature はないので、feature を指定しない限り、crate は辞書を組み込みません。

### 組み込む辞書

| feature | 辞書 | 言語 |
| --- | --- | --- |
| `embed-ipadic` | IPADIC | 日本語 |
| `embed-ipadic-neologd` | IPADIC NEologd | 日本語 |
| `embed-unidic` | UniDic | 日本語 |
| `embed-unidic-cwj` | UniDic CWJ | 日本語 |
| `embed-unidic-csj` | UniDic CSJ | 日本語 |
| `embed-sudachidict` | SudachiDict | 日本語 |
| `embed-jumandic` | JUMAN 辞書 | 日本語 |
| `embed-ko-dic` | ko-dic | 韓国語 |
| `embed-cc-cedict` | CC-CEDICT | 中国語 |
| `embed-jieba` | Jieba | 中国語 |

組み込んだ辞書は、`embedded://ipadic` のような URI `embedded://<名前>` で読み込みます。辞書の大きさは大きく異なります。組み込んだときの大きさは、UniDic CWJ と UniDic CSJ がそれぞれ約 1.3 GB、IPADIC NEologd が約 700 MB です。1 つのバイナリにすべての辞書は入りません。x86-64 の Linux では、10 個すべてを組み込んだバイナリのリンクが失敗します（[トラブルシューティング](troubleshooting.md)を参照）。

組み込まない辞書は、URI の代わりにディレクトリのパスを渡して読み込みます。辞書の入手先は、[Lindera の辞書](https://lindera.github.io/lindera/concepts/dictionaries.html)のページにあります。

### トークンフィルター `japanese_dependency`

| feature | 追加されるもの |
| --- | --- |
| `dependency` | トークンフィルター `japanese_dependency`。モデルはファイルで渡します |
| `embed-dependency-ipadic` | このフィルターと、組み込んだ IPADIC 用のモデル（`model: "embedded://ipadic"`） |
| `embed-dependency-unidic` | このフィルターと、組み込んだ UniDic 用のモデル |
| `embed-dependency-unidic-cwj` | このフィルターと、組み込んだ UniDic CWJ 用のモデル |
| `embed-dependency-unidic-csj` | このフィルターと、組み込んだ UniDic CSJ 用のモデル |

`japanese_dependency` は、日本語のテキストの文節の係り受けを解析します。このフィルターだけでは、解析の結果は索引に入りません。トークンを追加も削除も書き換えもせず、Tantivy のトークンが持てるのはテキストとオフセットと位置だけだからです。このフィルターの後に、どのビルドにもある Lindera のトークンフィルター `japanese_dependency_pair` を置くと、索引に入れる単語のペアができます。手順は[係り受けペアによる検索](dependency_pairs.md)にあります。

これらの feature がないと、`LinderaTokenizer::from_file` は `japanese_dependency` を指定した設定ファイルを受け付けません。
