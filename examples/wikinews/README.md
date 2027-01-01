# Search Wikinews in a web application

[`examples/wikinews/`](./) is a small web application in Rust: it puts the articles of the Japanese [Wikinews](https://ja.wikinews.org/) into a Tantivy index, and searches them from a page in a browser, by keywords, by vectors, and by the hybrid of the two. Where [`examples/dependency_pairs.rs`](../dependency_pairs.rs) prints tables for 20 handmade documents, this one is something to use, on some thousands of real articles, and its code is commented for a reader who is new to full-text search and to vector search. With a switch on the page, the search by keywords also counts the dependency pairs of the query, which the index has. It is the example of the same name of [lindera-sqlite](https://github.com/lindera/lindera-sqlite/tree/main/examples/wikinews), with the same page and the same API, on Tantivy.

The example is a Cargo project of its own, out of the package `lindera-tantivy`, so that its dependencies do not reach the builds of the crate. It reads the dictionary and the model of the dependency filter from files, which it downloads, and not from inside the build. CI checks its format, and runs clippy and its tests, with the feature `embedded`, on Linux alone; it does not run the programs.

| File | Contents |
| --- | --- |
| [`src/lib.rs`](src/lib.rs) | What the two programs share: the fields of the index, the tokenizers, and the three ways to search. Start reading here |
| [`src/bin/index.rs`](src/bin/index.rs) | Downloads the dump of Wikinews, the dictionary, the model of the dependency filter and the embedding model, and makes the index: the articles, their words, their dependency pairs, and their embeddings |
| [`src/bin/server.rs`](src/bin/server.rs), [`src/server.rs`](src/server.rs) | The HTTP server, made with [tiny_http](https://crates.io/crates/tiny_http): the page, and a JSON API |
| [`src/embedder.rs`](src/embedder.rs) | The embedding model, run with [candle](https://github.com/huggingface/candle) |
| [`src/dump.rs`](src/dump.rs), [`src/resources.rs`](src/resources.rs) | Reading the dump, and the downloads |
| [`static/index.html`](static/index.html) | The page, in plain JavaScript |
| [`tests/wikinews.rs`](tests/wikinews.rs) | The tests of the index, of the search and of the server, which need no embedding model |

## How it searches

The index is a directory with a Tantivy index and a file of embeddings. A document of the Tantivy index is an article, with these fields:

| Field | Tokenizer | Terms |
| --- | --- | --- |
| `title`, `text` | `LinderaTokenizer` with the filter `japanese_base_form`, and the nouns, the verbs and the adjectives alone | The words: 地震, 起きる |
| `pairs` | `LinderaTokenizer` with the filters `japanese_dependency` and `japanese_dependency_pair` (`PairForm::Word`), given the title and the text | The dependency pairs: `首相>表明` |
| `particles` | The same, with `PairForm::WordParticle` | The pairs with the particle: `首相/が>表明` |

The tokenizers are those of [Search with Dependency Pairs](https://lindera.github.io/lindera-tantivy/guide/dependency_pairs.html). The file `vectors.bin` has one embedding of [cl-nagoya/ruri-v3-30m](https://huggingface.co/cl-nagoya/ruri-v3-30m), 256 numbers, for each article, made of its title and its text. Tantivy has no search by vectors, so the example compares the embedding of the query with that of every article, which is exact, and fast enough for some thousands of them.

| Way | Ranking |
| --- | --- |
| Keywords | An OR of the words of the query in `title` and `text`: a `BooleanQuery` of `TermQuery`, by BM25. The words are those of the index: the query goes through the tokenizer of the field, so 地震が起きました looks for 地震 and 起きる |
| Vectors | The cosine distance between the embedding of the query and those of the articles |
| Hybrid | Reciprocal rank fusion of the first 100 of each of the two: the sum of 1 / (60 + place) |

The keywords find an article by the words it has, and the vectors by what it means. The page shows, under each result, its place in each of the two rankings, so that one sees which of them found it.

The switch 係り受け of the page, next to the ways to search, turns the dependencies on and off, and is on at first. With it on, the query of the keywords has the OR of the words with `Occur::Must`, and with `Occur::Should` a `ConstScoreQuery` for each pair of the query: it adds to the score of an article 0.25 for each pair of the query that it has, and 0.5 for each pair with the particle, the weights of [Measuring the Weights](https://lindera.github.io/lindera-tantivy/guide/measuring_weights.html). The pairs reorder the articles that the words find, and find none themselves; the hybrid fuses the ranking that they give with the vectors. The vectors alone do not use them, and the switch is disabled in that way.

The pairs of a query are made as its words are, through the tokenizers of the fields `pairs` and `particles`. The page shows the pairs of the query, and under each result those that the article has, which the example finds with one `TermQuery` for each pair. The articles of the same score come in the order of their ids: the collector sorts by the score, then by the fast field `id`.

## Run it

From the root of the repository:

```shell
cargo run --release --manifest-path examples/wikinews/Cargo.toml --bin index
cargo run --release --manifest-path examples/wikinews/Cargo.toml --bin server
```

Then open <http://127.0.0.1:8000/>. The server listens on the loopback address alone unless `--host` says otherwise; it has no authentication, and answers the searches on four threads.

The programs are built with the dependency filter alone, the feature `dependency` of `lindera-tantivy`, and have no dictionary inside: `index` is 23 MB and `server` 17 MB. `index` downloads the dictionary, IPADIC, and the model of the dependency filter for it, from the [release of Lindera](https://github.com/lindera/lindera/releases) of the version of the build, which `lindera::get_version()` tells: `lindera-ipadic-7.5.0.zip`, 10.5 MB, and `lindera-dependency-ipadic-7.5.0.zip`, 2.9 MB, which unpack to 52 MB in `examples/wikinews/data/lindera-7.5.0/`. A dictionary and the code that reads it have to be of the same version; `--lindera-version` names another. `--dictionary` and `--dependency-model` give a dictionary and a model at hand instead of the download; with `embedded://ipadic` for both, the example runs on a build with `--features embedded`, which has the two inside, and whose programs are 77 MB and 71 MB. The pairs and the embeddings of the index are the same either way.

`index` also downloads the latest dump of the search index of the Japanese Wikinews from <https://dumps.wikimedia.org/other/cirrus_search_index/>, which has the text of each page without its markup, into `examples/wikinews/data/`, and the three files of the embedding model, 147 MB, from the Hugging Face Hub. With the dump of 20261129, a file of 6.4 MB with 4,613 pages, it indexed the 4,111 that have a text, the others being redirects, in 160 and 126 seconds in two runs on a Ryzen AI Max+ 395, without a GPU, and made an index of 21 MB, 17 MB of Tantivy and 4.2 MB of embeddings, with 292,770 different pairs without the particle. The model reads up to 2,048 tokens of an article, which cuts 13 of those articles. `--limit 200` indexes the first 200 articles alone, to try the example quickly. `--force` makes the index again when it is there. The index names the dictionary and the model by their paths, so make it again when the repository moves.

Most of that time is the embedding model. `index` embeds one article on each core at a time, 32 on that machine, which took up to 4.6 GB of memory; `--threads` gives another number. candle can also spread the computation of one text over the cores, which is slower for a model this small, so the two programs turn that off, by setting the environment variable `RAYON_NUM_THREADS` to 1 unless it is set.

The tests download nothing. With the feature `embedded`, they take the dictionary and the model that are inside the build; without it, they read those that `index` downloaded, and the tests of the index and of the server say that they are skipped when the two are not there:

```shell
cargo test --manifest-path examples/wikinews/Cargo.toml --features embedded
```

## What the three ways find

With that index, a search took 1 to 18 milliseconds by keywords, 8 to 13 by vectors, and 9 to 22 by the hybrid, for the queries of this page and 1 to 20 results; the dependencies added 3 milliseconds or less.

The query お金の価値が下がって物の値段が上がる describes inflation in words that an article on it need not have. Its words in the index are お金, 上がる, 下がる, 価値, 値段 and 物. The first three results of each way:

| Place | Keywords | Vectors | Hybrid |
| --- | --- | --- | --- |
| 1 | 「イラク・ディナールの価値が上がる」と虚偽で勧誘、詐欺未遂で男3人を逮捕 | インドネシア・ルピア急落、1ドル10397.4ルピアに | 都内23区の中古マンションの平均価格が史上初の1.2億円超え (keywords 4, vectors 15) |
| 2 | 九州北部沿岸に大量の漂着物―医療廃棄物は5,000点近くに | インドネシアで石油製品が平均2倍以上の値上げ | 「イラク・ディナールの価値が上がる」と虚偽で勧誘、詐欺未遂で男3人を逮捕 (keywords 1, vectors 20) |
| 3 | 落とし物に関する情報、インターネットで公開へ―遺失物法改正案 | ジンバブエでまた超デノミ実施 | インドネシア大幅利上げ、1週間物市場介入金利を8.5%に (keywords 5, vectors 24) |

The keywords find articles that have 価値, 上がる or 物, whatever they are about; the vectors find a currency that falls and prices that rise. The hybrid puts first what both rankings have, so here, where the words of the query lead the keywords astray, it is not better than the vectors alone: the fall of the rupiah is its sixth, at the places 67 and 1. For a query made of the words of the articles, such as 地震 津波, both rankings find articles on earthquakes and tsunamis, and the first of the hybrid, 東日本大震災 岩手県宮古市で37.9mの大津波 - 東大地震研究所調査, is the eleventh of the keywords and the first of the vectors. Neither of the two queries changes with the switch of the dependencies: 地震 津波 has no pair, and no article among the first 20 of the keywords has a pair of the other.

## What the dependencies change

The query 首相が辞任を表明した has the words する, 表明, 辞任 and 首相, and the pairs `辞任>表明`, `首相>表明`, `辞任/を>表明` and `首相/が>表明`. The first five results of the keywords, with the switch off and on:

| Place | Off | BM25 | On | BM25 + pairs | Pairs of the article |
| --- | --- | --- | --- | --- | --- |
| 1 | イラクのマリキ首相が辞任を表明 | 34.12 | イラクのマリキ首相が辞任を表明 | 34.12 + 1.50 | `辞任>表明` `首相>表明` `辞任/を>表明` `首相/が>表明` |
| 2 | 石破首相が辞任を正式表明 | 33.78 | 石破首相が辞任を正式表明 | 33.78 + 1.50 | `辞任>表明` `首相>表明` `辞任/を>表明` `首相/が>表明` |
| 3 | 安倍首相、辞任の意向を表明 - 所信表明直後 | 32.64 | 安倍首相、辞任の意向を表明 - 所信表明直後 | 32.64 + 0.25 | `首相>表明` |
| 4 | 立憲民主党の枝野代表が辞任の意向を表明 | 25.01 | 福田首相、辞意を表明 - 在任1年、改造後1ヶ月で | 24.89 + 1.00 | `辞任>表明` `首相>表明` `辞任/を>表明` |
| 5 | 福田首相、辞意を表明 - 在任1年、改造後1ヶ月で | 24.89 | 立憲民主党の枝野代表が辞任の意向を表明 | 25.01 + 0.00 | |

The same five articles come first either way, as the words find them; the pairs reorder them. The article where a prime minister states a resignation goes above the one where the leader of a party does, which has the words 辞任 and 表明 and no pair of the query. The third shows a limit of the pairs: it is as much on the subject as the first two, but it writes 辞任の意向を表明, where 辞任 depends on 意向 and not on 表明, so it has one pair of the query and not four. In the hybrid, the same four articles are the first four with the switch off and on, in the same order: the vectors, which do not change, count as much as the keywords there. How much the pairs help a ranking is measured, on quiz questions, in [Measuring the Weights](https://lindera.github.io/lindera-tantivy/guide/measuring_weights.html); this example shows what they do, on one query.

The API gives the same as JSON. `GET /api/search?q=首相が辞任を表明した&mode=hybrid&limit=1`, with the query percent-encoded, answers, with the categories and the snippet shortened here:

```json
{
    "query": "首相が辞任を表明した",
    "mode": "hybrid",
    "dependency": true,
    "terms": ["する", "表明", "辞任", "首相"],
    "pairs": ["辞任>表明", "首相>表明", "辞任/を>表明", "首相/が>表明"],
    "results": [
        {
            "id": 25637,
            "title": "イラクのマリキ首相が辞任を表明",
            "url": "https://ja.wikinews.org/?curid=25637",
            "created": "2014-08-16T01:37:25Z",
            "categories": ["2014年8月16日", "イラク", "政治"],
            "snippet": [["【2014年8月16日】 イラクのマリキ", false], ["首相", true], ["がイラク現地時間の14日(UTC+3)に、現職の", false]],
            "score": 0.03278688524590164,
            "keyword": {
                "place": 1,
                "score": 35.618202,
                "words": 34.118202,
                "pairs": ["辞任>表明", "首相>表明", "辞任/を>表明", "首相/が>表明"]
            },
            "vector": {"place": 1, "distance": 0.11288601}
        }
    ],
    "milliseconds": 10.1
}
```

`mode` is `keyword`, `vector` or `hybrid`, `dependency` is `on`, which it is without the parameter, or `off`, and `limit` is 1 to 50. `pairs` has the pairs of the query, and `keyword` of a result its score, the part of it that the words give, and the pairs that the article has. `snippet` is a list of pieces of text, each with whether it is a word that matches, which the page marks. `GET /api/info` tells the number of the articles, the dump and the embedding model of the index.

## What differs from the example of lindera-sqlite

The page, the API and the three ways to search are the same. With the same dump, the words and the pairs of the queries of this page, the number of different pairs, and the places that the vectors give to the articles of the tables of this page are the same too. These differ:

- The scores of the keywords. Tantivy computes BM25 for `title` and for `text` apart, and adds the two, where the `bm25()` of FTS5 is one number for the row; the weights of the pairs are those measured for each, 0.25 and 0.5 here, 1 and 0.05 there. So the keywords do not rank the articles in the same order.
- The snippet. It is the part of the text that the `SnippetGenerator` of Tantivy chooses, up to 360 bytes, about 120 Japanese characters, where FTS5 counts tokens.
- The embeddings are computed with candle, in Rust, where that example uses the Python library sentence-transformers. For 60 articles, the first 30 of the dump and the 30 longest, the two give the same vectors: the lowest cosine similarity is 1.000000, and the largest difference of a number 0.000001.
- There is no configuration in YAML: the programs build the tokenizers in code.

## The articles

The text of Wikinews is under the [Creative Commons Attribution 4.0](https://creativecommons.org/licenses/by/4.0/) license, as the site states. The repository has none of it: `index` downloads the dump, and `.gitignore` leaves `examples/wikinews/data/` out. The page names Wikinews and the license, and links each result to its article.
