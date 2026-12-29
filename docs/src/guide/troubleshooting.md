# Troubleshooting

## `commit` returns "An error occurred in a thread"

A Tantivy tokenizer cannot return an error, so `LinderaTokenizer` panics when Lindera returns one for a text. In an index, `add_document` has returned `Ok`, the thread that indexes the document panics, and `IndexWriter::commit` returns an error with the message "An error occurred in a thread". The message of Lindera is in the output of the panic only, on standard error.

The token filter `japanese_dependency_pair` without `japanese_dependency` before it is such a case: it returns an error for a text that has a token, and the panic has the message of the filter. For 犬が人を噛んだ。, a test of the crate prints:

```text
called `Result::unwrap()` on an `Err` value: LinderaError { kind: Args, source: japanese_dependency_pair: token 0 ("犬") has no dependency; put the token filter japanese_dependency before this one }
```

Put `japanese_dependency` before `japanese_dependency_pair`, as [Search with Dependency Pairs](dependency_pairs.md#a-configuration-file-for-a-field-of-pairs) does.

## A phrase no longer finds a text after an update

Up to version 7.4.2, a token that a filter joined from others, as `japanese_compound_word` does, kept all of their positions. It now has one, and the next token is at the next position (see [Architecture](../development/architecture.md#from-a-text-to-the-tokens-of-tantivy)). An index that an earlier version made has the old positions, so a phrase that goes on after a joined token does not find its texts: make the index again. The same goes for a compound that `korean_decompound` kept in its mode `mixed`, when a filter after it dropped all the fragments of the compound.

An index made with `examples/lindera.yml` of an earlier version has to be made again too, when the program takes the new file: the tokens of the numbers have changed, and the opening brackets, the particles that join clauses, such as て, and the ASCII symbols are no longer tokens.

Lindera 7.5.0 changes the tokens of two more kinds of index, which have to be made again as well:

- An index made with SudachiDict. The dictionary is a newer release, which adds and removes words: 防災庁 is one token, and was 防災 and 庁.
- An index made with the filter `lowercase` or `uppercase` from texts with titlecase letters, which hold an uppercase and a lowercase letter in one character. `lowercase` left ǅungla as it was, and gives ǆungla now.

Any other index stays as it is.

## The link fails with "relocation R_X86_64_PC32 out of range"

One binary cannot embed all the dictionaries: they add up to about 4.4 GB, and on x86-64 Linux a binary with all ten fails to link with this message. Turn on the features of the dictionaries that the program uses only, and load the others from their directories (see [Installation](installation.md)).

## `from_file` rejects `japanese_dependency`

The token filter `japanese_dependency` is in a build with the feature `dependency`, or with one of the features `embed-dependency-*`, which turn it on. Without them, `LinderaTokenizer::from_file` returns an error for a configuration file that names the filter, and the message has:

```text
the token filter japanese_dependency needs a build with the feature `dependency`
```

## `new` returns an error

`LinderaTokenizer::new` reads the configuration file named by the environment variable `LINDERA_CONFIG_FILE`, and returns an error when the variable is not set, nor its former name `LINDERA_CONFIG_PATH`, or when the file cannot be read or is not a valid configuration. See [Tokenizers](tokenizer.md#from-the-environment).

## A warning about `LINDERA_CONFIG_PATH`

`LINDERA_CONFIG_PATH` is the former name of `LINDERA_CONFIG_FILE`. When only the former is set, Lindera reads it, and writes this warning to standard error:

```text
Warning: LINDERA_CONFIG_PATH is deprecated and will be removed in v8.0.0; set LINDERA_CONFIG_FILE instead
```

When both are set, Lindera reads `LINDERA_CONFIG_FILE`, and the warning says that `LINDERA_CONFIG_PATH` is ignored. Set `LINDERA_CONFIG_FILE` only.
