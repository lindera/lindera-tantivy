# lindera-tantivy

[日本語](https://lindera.github.io/lindera-tantivy/ja/)

lindera-tantivy is a tokenizer for [Tantivy](https://github.com/quickwit-oss/tantivy), a full-text search engine library in Rust, that tokenizes text with [Lindera](https://github.com/lindera/lindera), a morphological analyzer for Japanese, Korean, and Chinese. Its type `LinderaTokenizer` implements the trait `Tokenizer` of Tantivy, so an index registers it under a name, and a field of text names it:

```rust
index.tokenizers().register("lang_ja", tokenizer);
```

## What it is for

The tokenizer `default` of Tantivy splits text where the letters and the digits stop, and the kanji and the kana are letters, so a Japanese sentence is one token up to its punctuation. Japanese and Chinese text has no spaces between words, and Korean text joins particles to words, so the tokenizers of Tantivy do not find their words. With lindera-tantivy, an index gets the words that Lindera finds, in the forms and with the parts of speech that its filters keep.

With the token filters `japanese_dependency` and `japanese_dependency_pair` of Lindera, a field can also have the dependencies between the bunsetsu of a Japanese text, as pairs of words. See [Search with Dependency Pairs](guide/dependency_pairs.md).

## What it runs with

| | Supported |
| --- | --- |
| Tantivy | 0.27 |
| Lindera | 7.4 |
| Rust | Stable, beta, and nightly, which CI tests |
| Dictionaries | IPADIC, IPADIC NEologd, UniDic, UniDic CWJ, UniDic CSJ, JUMAN, and SudachiDict for Japanese, ko-dic for Korean, CC-CEDICT and Jieba for Chinese, embedded in the binary or loaded from a directory |

## Where to go

| You want to | Read |
| --- | --- |
| Add the crate to a project | [Installation](guide/installation.md) |
| Index and search a text | [Quick Start](guide/quickstart.md) |
| Make a tokenizer in code, from a file, or from an environment variable | [Tokenizers](guide/tokenizer.md) |
| Normalize the text, or filter the tokens | [Configuration File](guide/configuration.md) |
| Tokenize Korean or Chinese, or use UniDic | [Other Dictionaries](guide/languages.md) |
| Rank documents by the relations of their words | [Search with Dependency Pairs](guide/dependency_pairs.md) |
| Know what an error means | [Troubleshooting](guide/troubleshooting.md) |
| Look up a type or a method | [API Reference](guide/api_reference.md) |
| Change the crate itself | [Build](development/build.md), the first page of the developer guide |

## License

lindera-tantivy is released under the [MIT License](https://github.com/lindera/lindera-tantivy/blob/main/LICENSE). Each dictionary has a license of its own.
