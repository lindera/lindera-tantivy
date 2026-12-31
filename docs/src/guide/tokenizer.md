# Tokenizers

A [`LinderaTokenizer`](https://docs.rs/lindera-tantivy/latest/lindera_tantivy/tokenizer/struct.LinderaTokenizer.html) is made in one of three ways, and then registered in an index under a name, which the fields of text name:

| Made from | Method | Example |
| --- | --- | --- |
| A Lindera `Segmenter`, in code | [`from_segmenter`](https://docs.rs/lindera-tantivy/latest/lindera_tantivy/tokenizer/struct.LinderaTokenizer.html#method.from_segmenter) | [Quick Start](quickstart.md) |
| A Lindera configuration file | [`from_file`](https://docs.rs/lindera-tantivy/latest/lindera_tantivy/tokenizer/struct.LinderaTokenizer.html#method.from_file) | [Configuration File](configuration.md) |
| The configuration file named by the environment variable `LINDERA_CONFIG_FILE` | [`new`](https://docs.rs/lindera-tantivy/latest/lindera_tantivy/tokenizer/struct.LinderaTokenizer.html#method.new) | See below |

`from_file` and `new` return an error when the file cannot be read, when it is not YAML, or when Lindera rejects the configuration, for a dictionary that the binary does not have, for instance. `from_segmenter` cannot fail: `load_dictionary` of Lindera, which the `Segmenter` needs, returns the errors of the dictionary.

## In code

`from_segmenter` takes a `Segmenter`, which has the dictionary, the mode, and the user dictionary, if any:

- The dictionary comes from `load_dictionary` of Lindera, with `embedded://<name>` for a dictionary that the binary embeds, or with the path of its directory (see [Installation](installation.md)).
- The mode is `Mode::Normal`, or `Mode::Decompose`, which adds a cost to long words, so that a long compound is split into shorter words. The [segmenter of Lindera](https://lindera.github.io/lindera/lindera/segmenter.html) has the details.
- A [user dictionary](https://lindera.github.io/lindera/concepts/user_dictionary.html) adds words to the dictionary.

The tokenizer then gets the filters of Lindera, in the order in which they are added:

- [`append_character_filter`](https://docs.rs/lindera-tantivy/latest/lindera_tantivy/tokenizer/struct.LinderaTokenizer.html#method.append_character_filter) adds a filter that changes the text before the segmenter reads it, such as the normalization of Unicode.
- [`append_token_filter`](https://docs.rs/lindera-tantivy/latest/lindera_tantivy/tokenizer/struct.LinderaTokenizer.html#method.append_token_filter) adds a filter that changes the tokens after it, such as the one that drops the tokens of some parts of speech.

The [filters of Lindera](https://lindera.github.io/lindera/lindera-analysis/filters.html) lists them.

## From a file

`from_file` reads a Lindera configuration file, in YAML, which names the dictionary, the mode, the user dictionary and the filters. The same file serves every program that reads it, so the tokenizers of an index and of the program that queries it can be the same without the same code. [Configuration File](configuration.md) shows one.

## From the environment

`new` reads the configuration file whose path is in the environment variable `LINDERA_CONFIG_FILE`, so that the file can change without a change of the program. When `LINDERA_CONFIG_FILE` is not set, Lindera reads the former name of the variable, `LINDERA_CONFIG_PATH`, and writes a warning to standard error. Lindera 8.0.0 will stop reading `LINDERA_CONFIG_PATH`. When neither is set, `new` returns an error.

## With the filters of Tantivy

[`TextAnalyzer`](https://docs.rs/tantivy/latest/tantivy/tokenizer/struct.TextAnalyzer.html) is the type of Tantivy that puts filters after a tokenizer. `TextAnalyzer::builder` takes a `LinderaTokenizer`, made in any of the three ways. [`examples/tokenize.rs`](https://github.com/lindera/lindera-tantivy/blob/main/examples/tokenize.rs) adds two token filters of Lindera to a tokenizer, [`JapaneseBaseFormTokenFilter`](https://docs.rs/lindera/latest/lindera/analysis/token_filter/japanese_base_form/struct.JapaneseBaseFormTokenFilter.html) and [`JapaneseStopTagsTokenFilter`](https://docs.rs/lindera/latest/lindera/analysis/token_filter/japanese_stop_tags/struct.JapaneseStopTagsTokenFilter.html), builds an analyzer of it with the filter [`LowerCaser`](https://docs.rs/tantivy/latest/tantivy/tokenizer/struct.LowerCaser.html) of Tantivy, and prints each token of a text with its offsets, in bytes, and its position:

```rust
{{#include ../../../examples/tokenize.rs:example}}
```

The first argument is the dictionary, IPADIC embedded in the binary here. It can be the directory of a built dictionary too, which needs no feature:

```shell
cargo run --example tokenize --features embed-ipadic -- embedded://ipadic
```

<!-- markdownlint-disable MD010 -->

```text
関西国際空港	0-18	0
限定	18-24	1
トートバッグ	24-42	2
```

<!-- markdownlint-enable MD010 -->

These are nouns, which the filters leave as they are. A second argument is another text:

```shell
cargo run --example tokenize --features embed-ipadic -- embedded://ipadic Tantivyで東京を検索した
```

<!-- markdownlint-disable MD010 -->

```text
tantivy	0-7	0
東京	10-16	2
検索	19-25	4
する	25-28	5
```

<!-- markdownlint-enable MD010 -->

The filters of Lindera run first. `JapaneseBaseFormTokenFilter` turns し into する, its base form, and `JapaneseStopTagsTokenFilter` drops the particles で and を and the auxiliary verb た, and leaves their positions empty. The filters of Tantivy run after them: `LowerCaser` turns Tantivy into tantivy. A token of Tantivy has neither a part of speech nor a base form, so a filter that reads them has to be a filter of Lindera, added with `append_token_filter` or named in the configuration file.

The tags of the example are a few of those of IPADIC, and another dictionary has other tags. [Configuration File](configuration.md) has a longer list, for a search.

## In an index

A tokenizer is registered under a name, which the options of a field of text name, as in the Quick Start:

```rust
index.tokenizers().register("lang_ja", tokenizer);
```

Tantivy then tokenizes the text of the field with it when a document is added, and `QueryParser` tokenizes the text of a query for the field with it too. `Index::tokenizer_for_field` gives the tokenizer of a field, for a program that makes its queries of the tokens itself, as [Search with Dependency Pairs](dependency_pairs.md) does.

A Tantivy tokenizer cannot return an error, so `LinderaTokenizer` panics when Lindera returns one for a text: see [Troubleshooting](troubleshooting.md).
