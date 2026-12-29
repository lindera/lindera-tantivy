# Configuration File

A Lindera configuration file, in YAML, names the dictionary, the mode, the user dictionary, and the filters of a tokenizer, and `LinderaTokenizer::from_file` makes the tokenizer of it. The [configuration of Lindera](https://lindera.github.io/lindera/lindera-analysis/configuration.html) describes the format, and the [filters of Lindera](https://lindera.github.io/lindera/lindera-analysis/filters.html) lists the filters and their arguments.

## An example

[`examples/lindera.yml`](https://github.com/lindera/lindera-tantivy/blob/main/examples/lindera.yml) makes a tokenizer of IPADIC for a search, which matches a text whatever its width of characters and its case:

```yaml
{{#include ../../../examples/lindera.yml}}
```

[lindera-sqlite](https://github.com/lindera/lindera-sqlite) and [lindera-duckdb](https://github.com/lindera/lindera-duckdb) have the same file, `resources/lindera.yml`, so the three make the same tokens of a text.

The character filters change the text before the segmenter reads it, in their order:

- `unicode_normalize` with `nfkc` turns the full-width letters and digits into the half-width ones, and the half-width kana into the full-width ones: ＴＯＫＹＯ becomes TOKYO.
- `japanese_iteration_mark` replaces the iteration marks of the kanji (々) and of the kana (ゝ, ゞ, ヽ and ヾ) with the characters that they repeat.
- `mapping` replaces strings: here リンデラ with Lindera.

The token filters change the tokens after it, in their order:

- `japanese_compound_word` joins the tokens in a row that have the tag listed into one token, tagged `名詞,数`: here the characters of a number in kanji, each of which is a token in IPADIC. The counter after the number stays a token of its own, since `japanese_number` does not convert a number joined with its counter.
- `japanese_number` writes a number in kanji in Arabic digits, when every character of the token is part of the number: 三十五 becomes 35. A word of the dictionary that has a number in it, such as 一つ or 十二月, stays as it is, so 12月 does not find 十二月.
- `japanese_stop_tags` drops the tokens of the parts of speech listed: the particles, with those that join clauses, such as て and ので, the auxiliary verbs, the punctuation, the brackets and the like.
- `japanese_katakana_stem` drops the long vowel mark at the end of a token in katakana longer than `min` characters, here four or more: コンピューター becomes コンピュータ.
- `remove_diacritical_mark` removes the diacritical marks of the Latin letters, with `japanese: false` leaving the dakuten and the handakuten of the kana.
- `lowercase` lowers the case of the Latin letters: TOKYO becomes tokyo.
- `mapping`, here a token filter, replaces strings in the tokens: the symbols with nothing. IPADIC gives an ASCII symbol the part of speech of nouns such as 検索, so `japanese_stop_tags` cannot drop the symbols alone. The symbols that are not ASCII are in the list for the tokens that have both, such as the last one of （笑）。, which is `)。`.
- `length` drops the tokens shorter than `min` characters: here those that `mapping` left empty.

So 三十五本 and 35本 both become the tokens 35 and 本, one after the other, and a text with either is found by 三十五本, by 35本, by 35 alone, and by `35 本` with a space, which `QueryParser` takes as two words. The counter is a word of the index too: 本, a book, also finds 三十五本.

`japanese_number` does not know what a number means. 二三日, two or three days, becomes 23 and 日, and a unit without a number, as in 単位は万円, becomes 10000 and 円. The query 十分 becomes 10 and 分, ten minutes, and does not find 十分な, enough, where 十分 is a word of the dictionary. To keep the numbers as they are written, remove `japanese_number`.

The symbols in the list of `mapping` are not words of the index: 東京,大阪 becomes 東京 and 大阪, a query of these symbols alone finds nothing, and C++ and C# both become c. A symbol that is not in the list, such as ♪ or €, stays a token. A symbol still keeps two numbers apart, so 3.5本 becomes 3, 5 and 本, and 1,200円 becomes 1, 200 and 円.

`lowercase` comes after the text is split, and IPADIC has the word Tシャツ, but not tシャツ. So Tシャツ becomes the token tシャツ, tシャツ becomes t and シャツ, and neither finds the other.

## The program

[`examples/tokenize_with_config.rs`](https://github.com/lindera/lindera-tantivy/blob/main/examples/tokenize_with_config.rs) makes the tokenizer from the file, indexes the documents of [`resources/shared/documents.tsv`](https://github.com/lindera/lindera-tantivy/blob/main/resources/shared/documents.tsv), and searches them for 東京 限定, 35本 and lindera:

```rust
{{#include ../../../examples/tokenize_with_config.rs}}
```

```shell
cargo run --example tokenize_with_config --features embed-ipadic
```

```text
Query String: 東京 限定
Parsed Query: BooleanQuery { subqueries: [(Should, TermQuery(Term(field=1, type=Str, "東京"))), (Should, TermQuery(Term(field=1, type=Str, "限定")))], minimum_number_should_match: 1 }
Search Result:
{"id":["2"],"text":["東京国際空港で限定のお土産を買った。"]}
{"id":["1"],"text":["関西国際空港限定トートバッグを買った。"]}
{"id":["3"],"text":["関西の空港から東京へ飛んだ。"]}
Query String: 35本
Parsed Query: PhraseQuery { field: Field(1), phrase_terms: [(0, Term(field=1, type=Str, "35")), (1, Term(field=1, type=Str, "本"))], slop: 0 }
Search Result:
{"id":["5"],"text":["鉛筆を三十五本買った。"]}
{"id":["6"],"text":["鉛筆を35本買った。"]}
Query String: lindera
Parsed Query: TermQuery(Term(field=1, type=Str, "lindera"))
Search Result:
{"id":["7"],"text":["Linderaを使う。"]}
```

`QueryParser` splits a query at its spaces, and tokenizes each word with the tokenizer of the field. 東京 限定 is two terms, and a document with any of them is found: the document 2, which has both, comes first. 35本 is one word of two tokens, which makes a phrase, and finds 三十五本 too. lindera finds Lindera, which is lindera in the index. The file names `embedded://ipadic`, so the program needs the feature `embed-ipadic`.

## A user dictionary

A user dictionary adds words that the dictionary does not have. `user_dictionary` under `segmenter` is the path of its file, as `examples/lindera.yml` has it in a comment. A relative path starts from the working directory of the program. The [user dictionary of Lindera](https://lindera.github.io/lindera/concepts/user_dictionary.html) describes the format of the file.

The path has to be a string. Lindera ignores a mapping with `path` and `kind`, which the comment showed up to version 7.4.2, and writes a warning to the standard error. In Lindera 8.0.0 it will be an error.
