# Configuration File

A Lindera configuration file, in YAML, names the dictionary, the mode, the user dictionary, and the filters of a tokenizer, and `LinderaTokenizer::from_file` makes the tokenizer of it. The [configuration of Lindera](https://lindera.github.io/lindera/lindera-analysis/configuration.html) describes the format, and the [filters of Lindera](https://lindera.github.io/lindera/lindera-analysis/filters.html) lists the filters and their arguments.

## An example

[`examples/lindera.yml`](https://github.com/lindera/lindera-tantivy/blob/main/examples/lindera.yml) makes a tokenizer of IPADIC for a search, which matches a text whatever its width of characters and its case:

```yaml
{{#include ../../../examples/lindera.yml}}
```

The character filters change the text before the segmenter reads it, in their order:

- `unicode_normalize` with `nfkc` turns the full-width letters and digits into the half-width ones, and the half-width kana into the full-width ones: ＴＯＫＹＯ becomes TOKYO.
- `japanese_iteration_mark` replaces the iteration marks of the kanji (々) and of the kana (ゝ, ゞ, ヽ and ヾ) with the characters that they repeat.
- `mapping` replaces strings: here リンデラ with Lindera.

The token filters change the tokens after it, in their order:

- `japanese_compound_word` joins the tokens in a row that have the tag listed into one token, tagged `名詞,数`: here the characters of a number in kanji, each of which is a token in IPADIC. The counter after the number stays a token of its own, since `japanese_number` does not convert a number joined with its counter.
- `japanese_number` writes a number in kanji in Arabic digits, when every character of the token is part of the number: 三十五 becomes 35. A word of the dictionary that has a number in it, such as 一つ or 十二月, stays as it is, so 12月 does not find 十二月.
- `japanese_stop_tags` drops the tokens of the parts of speech listed, the particles, the auxiliary verbs, the symbols and the like.
- `japanese_katakana_stem` drops the long vowel mark at the end of a token in katakana longer than `min` characters, here four or more: コンピューター becomes コンピュータ.
- `remove_diacritical_mark` removes the diacritical marks of the Latin letters, with `japanese: false` leaving the dakuten and the handakuten of the kana.
- `lowercase` lowers the case of the Latin letters: TOKYO becomes tokyo.

So 三十五本 and 35本 both become the tokens 35 and 本, one after the other, and a text with either is found by 三十五本, by 35本, by 35 alone, and by `35 本` with a space, which `QueryParser` takes as two words. The counter is a word of the index too: 本, a book, also finds 三十五本.

`japanese_number` does not know what a number means. 二三日, two or three days, becomes 23 and 日, and a unit without a number, as in 単位は万円, becomes 10000 and 円. The query 十分 becomes 10 and 分, ten minutes, and does not find 十分な, enough, where 十分 is a word of the dictionary. To keep the numbers as they are written, remove `japanese_number`.

## The program

[`examples/tokenize_with_config.rs`](https://github.com/lindera/lindera-tantivy/blob/main/examples/tokenize_with_config.rs) is the program of the [Quick Start](quickstart.md), with the tokenizer made from the file, and the query ＴＯＫＹＯ, in full-width letters:

```rust
{{#include ../../../examples/tokenize_with_config.rs}}
```

```shell
cargo run --example tokenize_with_config --features embed-ipadic
```

```text
Query String: ＴＯＫＹＯ
Parsed Query: BooleanQuery { subqueries: [(Should, TermQuery(Term(field=1, type=Str, "tokyo"))), (Should, TermQuery(Term(field=2, type=Str, "tokyo")))], minimum_number_should_match: 1 }
Search Result:
{"body":["東京国際空港（とうきょうこくさいくうこう、英語: Tokyo International Airport）は、東京都大田区にある日本最大の空港。通称は羽田空港（はねだくうこう、英語: Haneda Airport）であり、単に「羽田」と呼ばれる場合もある。空港コードはHND。"],"id":["2"],"title":["東京国際空港"]}
```

`QueryParser` tokenizes the query with the tokenizer of the fields, so ＴＯＫＹＯ becomes the term tokyo for `title` (field 1) and for `body` (field 2). The article about Tokyo International Airport has Tokyo in its text, which the same filters made tokyo when it was indexed. The file names `embedded://ipadic`, so the program needs the feature `embed-ipadic`.

## A user dictionary

A user dictionary adds words that the dictionary does not have. It goes under `segmenter`, with its path and the kind of its format, where `examples/lindera.yml` has it in comments. The [user dictionary of Lindera](https://lindera.github.io/lindera/concepts/user_dictionary.html) describes its format.
