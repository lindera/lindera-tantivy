# Installation

lindera-tantivy is a crate on [crates.io](https://crates.io/crates/lindera-tantivy). Add it to `Cargo.toml` with Lindera and Tantivy, and turn on the feature of the dictionary that the binary embeds:

```toml
[dependencies]
lindera = "7.4.2"
lindera-tantivy = { version = "7.4.2", features = ["embed-ipadic"] }
tantivy = "0.27.0"
```

A version of lindera-tantivy has the number of the version of Lindera that it depends on. A program that makes the types of Lindera that it passes to lindera-tantivy, such as `Segmenter`, needs the same major version of lindera, so that Cargo builds one lindera for both.

## Features

Each feature turns on the feature of the same name of Lindera. No feature is on by default, so the crate embeds no dictionary unless a feature says so.

### Dictionaries to embed

| Feature | Dictionary | Language |
| --- | --- | --- |
| `embed-ipadic` | IPADIC | Japanese |
| `embed-ipadic-neologd` | IPADIC NEologd | Japanese |
| `embed-unidic` | UniDic | Japanese |
| `embed-unidic-cwj` | UniDic CWJ | Japanese |
| `embed-unidic-csj` | UniDic CSJ | Japanese |
| `embed-sudachidict` | SudachiDict | Japanese |
| `embed-jumandic` | JUMAN dictionary | Japanese |
| `embed-ko-dic` | ko-dic | Korean |
| `embed-cc-cedict` | CC-CEDICT | Chinese |
| `embed-jieba` | Jieba | Chinese |

An embedded dictionary is loaded with the URI `embedded://<name>`, such as `embedded://ipadic`. The dictionaries differ much in size: UniDic CWJ and UniDic CSJ are about 1.3 GB each when embedded, and IPADIC NEologd about 700 MB. One binary cannot embed all of them: on x86-64 Linux, a binary with all ten fails to link (see [Troubleshooting](troubleshooting.md)).

A dictionary that is not embedded is loaded from its directory, with the path in place of the URI. The [dictionaries of Lindera](https://lindera.github.io/lindera/concepts/dictionaries.html) tells where to get them.

### The token filter `japanese_dependency`

| Feature | What it adds |
| --- | --- |
| `dependency` | The token filter `japanese_dependency`, with the model given as a file |
| `embed-dependency-ipadic` | The filter, with the model for IPADIC embedded (`model: "embedded://ipadic"`) |
| `embed-dependency-unidic` | The filter, with the model for UniDic embedded |
| `embed-dependency-unidic-cwj` | The filter, with the model for UniDic CWJ embedded |
| `embed-dependency-unidic-csj` | The filter, with the model for UniDic CSJ embedded |

`japanese_dependency` analyzes the dependencies between the bunsetsu of a Japanese text. The filter alone puts nothing of its result in an index: it adds, removes and rewrites no token, and a Tantivy token holds only the text, the offsets and the position. After it, the token filter `japanese_dependency_pair` of Lindera, which is in every build, gives pairs of words to index. See [Search with Dependency Pairs](dependency_pairs.md).

Without these features, `LinderaTokenizer::from_file` rejects a configuration file that names `japanese_dependency`.
