# Architecture

The crate is small: it adapts the tokenizer of Lindera to the traits of Tantivy for tokenizers, which the crate `tantivy-tokenizer-api` defines.

| File | Contents |
| --- | --- |
| `src/lib.rs` | The documentation of the crate, with the features and the examples that docs.rs shows, and the two modules |
| `src/tokenizer.rs` | `LinderaTokenizer`, which implements the trait `Tokenizer`, and its unit tests |
| `src/stream.rs` | `LinderaTokenStream`, which implements the trait `TokenStream` |

## From a text to the tokens of Tantivy

`LinderaTokenizer` holds a tokenizer of Lindera, `lindera::analysis::tokenizer::Tokenizer`, and a `Token` of Tantivy that it reuses. When Tantivy indexes the text of a field, or `QueryParser` parses a query for it, Tantivy calls `token_stream` with the text:

1. The tokenizer of Lindera runs the character filters on the text, in their order, then the segmenter, which splits the text into tokens with the dictionary, then the token filters, in their order.
2. `token_stream` gives one position to each token that a filter joined from others, and returns a `LinderaTokenStream` with the tokens, which `advance` gives to Tantivy one after another.
3. For each, `advance` writes into the `Token` of Tantivy the surface of the token of Lindera as its text, its byte offsets in the text, its position, and its position length.

So the positions are those that Lindera gives, but for the joined tokens:

- A token filter that joins tokens, such as `japanese_compound_word`, leaves the joined token at the positions of all of them: 三十五 of 三十五本 is at 0 with the position length 3, and 本 is at 3. The queries of Tantivy compare the positions, and never read the position length. So `token_stream` gives 三十五 the position 0 alone, and moves 本 to 1, where it is after 35.
- A token filter that drops tokens leaves the positions of the others as they are, and a phrase query sees the gaps (see [Search with Dependency Pairs](../guide/dependency_pairs.md#the-five-ways)).
- `korean_decompound`, in its mode `mixed`, keeps a compound with its fragments. The compound has the positions of all its fragments, and they stay, as the fragments are at them. When a filter after it drops all the fragments, the compound is like a joined token, and has one position.

The details of the tokens of Lindera, such as the part of speech or the base form, do not reach Tantivy: a token filter that wants one in an index writes it as the surface, as `japanese_base_form` does.

## Why an error is a panic

The tokenizer of Lindera returns a `Result`, and the trait `Tokenizer` of Tantivy has no way to return an error: `token_stream` returns a token stream. So `token_stream` unwraps the result, and panics when Lindera returns an error. Tantivy runs the tokenizers of the documents in the threads of the `IndexWriter`, where the panic stops the thread, and `IndexWriter::commit` returns an error after (see [Troubleshooting](../guide/troubleshooting.md)).

## The three constructors

`new`, `from_file` and `from_segmenter` make the tokenizer of Lindera with `TokenizerBuilder::new`, `TokenizerBuilder::from_file` and `Tokenizer::new` of Lindera, and turn the errors of Lindera into `TantivyError::InvalidArgument`. `append_character_filter` and `append_token_filter` add a filter to it. Everything else, the dictionaries, the filters and the configuration files, is Lindera's.
