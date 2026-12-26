# Quick Start

This program, [`examples/ipadic.rs`](https://github.com/lindera/lindera-tantivy/blob/main/examples/ipadic.rs), puts three articles about airports in an index in memory, with a tokenizer of IPADIC for their titles and their texts, and searches them for 東京:

```rust
{{#include ../../../examples/ipadic.rs}}
```

The program:

1. Makes a schema of three fields: `id`, with the tokenizer `raw` of Tantivy, which keeps the text as one token, and `title` and `body`, with the tokenizer named `lang_ja`, with the frequencies and the positions of the tokens.
2. Makes a `LinderaTokenizer` from a `Segmenter` of IPADIC, embedded in the binary, in the mode `Normal`, without a user dictionary, and registers it as `lang_ja`.
3. Adds the three documents, and commits them.
4. Parses the query 東京 with `QueryParser` for `title` and `body`, which tokenizes it with `lang_ja`, and prints the documents that it finds, best first.

The function `main` is in `#[cfg(feature = "embed-ipadic")]`, and the one without the feature does nothing, so that the examples build with any feature. Run it with IPADIC embedded:

```shell
cargo run --example ipadic --features embed-ipadic
```

```text
Query String: 東京
Search Result:
{"body":["東京国際空港（とうきょうこくさいくうこう、英語: Tokyo International Airport）は、東京都大田区にある日本最大の空港。通称は羽田空港（はねだくうこう、英語: Haneda Airport）であり、単に「羽田」と呼ばれる場合もある。空港コードはHND。"],"id":["2"],"title":["東京国際空港"]}
{"body":["成田国際空港（なりたこくさいくうこう、英: Narita International Airport）は、千葉県成田市南東部から芝山町北部にかけて建設された日本最大の国際拠点空港である。首都圏東部（東京の東60km）に位置している。空港コードはNRT。"],"id":["1"],"title":["成田国際空港"]}
```

The article about Tokyo International Airport comes first, with 東京 in its title and in its text. The one about Narita has it in its text only, in 東京の東60km, and the one about Kansai does not have it. The tokenizer `default` of Tantivy would keep a title such as 東京国際空港 as one token, as it has no space and no punctuation (see [What it is for](../index.md#what-it-is-for)).

The first build embeds IPADIC, and takes about a minute on a machine with 32 cores.

## Next

- [Tokenizers](tokenizer.md): the other ways to make a tokenizer.
- [Configuration File](configuration.md): the same index, with a tokenizer made from a file, which normalizes the text and filters the tokens.
- [Other Dictionaries](languages.md): the same program with UniDic, ko-dic and CC-CEDICT.
