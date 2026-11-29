# Lindera tokenizer for Tantivy

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

[Lindera](https://github.com/lindera/lindera) Tokenizer for [Tantivy](https://github.com/tantivy-search/tantivy).

## Usage

Make sure you have activated the required dictionaries for the 　Lindera in Cargo.toml.
The following example enables IPADIC.

```toml
[dependencies]
lindera = "7.1.0"
lindera-tantivy = { version = "7.1.0", features = ["embed-ipadic"] }
```

### Features

Each feature turns on the feature of the same name of Lindera.

- Dictionaries to embed: `embed-ipadic`, `embed-ipadic-neologd`, `embed-unidic`, `embed-unidic-cwj`, `embed-unidic-csj`, `embed-sudachidict`, `embed-jumandic`, `embed-ko-dic`, `embed-cc-cedict` and `embed-jieba`. One binary cannot embed all of them.
- The token filter `japanese_dependency`: `dependency`, with the model given as a file, and `embed-dependency-ipadic`, `embed-dependency-unidic`, `embed-dependency-unidic-cwj` and `embed-dependency-unidic-csj`, with the model embedded. The result of the analysis is not indexed; [Search with dependency pairs](#search-with-dependency-pairs) shows how to index pairs of words made from it.

The `Features` section of the [API reference](https://docs.rs/lindera-tantivy) has the sizes of the dictionaries and what the token filter does in an index.

### Basic example

```rust
fn main() -> tantivy::Result<()> {
    use tantivy::{
        collector::TopDocs,
        doc,
        query::QueryParser,
        schema::{IndexRecordOption, Schema, TextFieldIndexing, TextOptions},
        Document, Index, TantivyDocument,
    };

    use lindera::{dictionary::load_dictionary, mode::Mode, segmenter::Segmenter};
    use lindera_tantivy::tokenizer::LinderaTokenizer;

    // create schema builder
    let mut schema_builder = Schema::builder();

    // add id field
    let id = schema_builder.add_text_field(
        "id",
        TextOptions::default()
            .set_indexing_options(
                TextFieldIndexing::default()
                    .set_tokenizer("raw")
                    .set_index_option(IndexRecordOption::Basic),
            )
            .set_stored(),
    );

    // add title field
    let title = schema_builder.add_text_field(
        "title",
        TextOptions::default()
            .set_indexing_options(
                TextFieldIndexing::default()
                    .set_tokenizer("lang_ja")
                    .set_index_option(IndexRecordOption::WithFreqsAndPositions),
            )
            .set_stored(),
    );

    // add body field
    let body = schema_builder.add_text_field(
        "body",
        TextOptions::default()
            .set_indexing_options(
                TextFieldIndexing::default()
                    .set_tokenizer("lang_ja")
                    .set_index_option(IndexRecordOption::WithFreqsAndPositions),
            )
            .set_stored(),
    );

    // build schema
    let schema = schema_builder.build();

    // create index on memory
    let index = Index::create_in_ram(schema.clone());

    // Tokenizer with IPADIC
    let mode = Mode::Normal;
    let dictionary = load_dictionary("embedded://ipadic").unwrap();
    let user_dictionary = None;
    let segmenter = Segmenter::new(mode, dictionary, user_dictionary);
    let tokenizer = LinderaTokenizer::from_segmenter(segmenter);

    // register Lindera tokenizer
    index.tokenizers().register("lang_ja", tokenizer);

    // create index writer
    let mut index_writer = index.writer(50_000_000)?;

    // add document
    index_writer.add_document(doc!(
    id => "1",
    title => "成田国際空港",
    body => "成田国際空港（なりたこくさいくうこう、英: Narita International Airport）は、千葉県成田市南東部から芝山町北部にかけて建設された日本最大の国際拠点空港である。首都圏東部（東京の東60km）に位置している。空港コードはNRT。"
    )).unwrap();

    // add document
    index_writer.add_document(doc!(
    id => "2",
    title => "東京国際空港",
    body => "東京国際空港（とうきょうこくさいくうこう、英語: Tokyo International Airport）は、東京都大田区にある日本最大の空港。通称は羽田空港（はねだくうこう、英語: Haneda Airport）であり、単に「羽田」と呼ばれる場合もある。空港コードはHND。"
    )).unwrap();

    // add document
    index_writer.add_document(doc!(
    id => "3",
    title => "関西国際空港",
    body => "関西国際空港（かんさいこくさいくうこう、英: Kansai International Airport）は大阪市の南西35㎞に位置する西日本の国際的な玄関口であり、関西三空港の一つとして大阪国際空港（伊丹空港）、神戸空港とともに関西エアポート株式会社によって一体運営が行われている。"
    )).unwrap();

    // commit
    index_writer.commit()?;

    // create reader
    let reader = index.reader()?;

    // create searcher
    let searcher = reader.searcher();

    // create querhy parser
    let query_parser = QueryParser::for_index(&index, vec![title, body]);

    // parse query
    let query_str = "東京";
    let query = query_parser.parse_query(query_str)?;
    println!("Query String: {}", query_str);

    // search
    let top_docs = searcher.search(&query, &TopDocs::with_limit(10).order_by_score())?;
    println!("Search Result:");
    for (_, doc_address) in top_docs {
        let retrieved_doc: TantivyDocument = searcher.doc(doc_address)?;
        println!("{}", retrieved_doc.to_json(&schema));
    }

    Ok(())
}
```

### Config by YAML

```rust
use std::path::PathBuf;

fn main() -> tantivy::Result<()> {
    use tantivy::{
        collector::TopDocs,
        doc,
        query::QueryParser,
        schema::{IndexRecordOption, Schema, TextFieldIndexing, TextOptions},
        Document, Index, TantivyDocument,
    };

    use lindera_tantivy::tokenizer::LinderaTokenizer;

    // create schema builder
    let mut schema_builder = Schema::builder();

    // add id field
    let id = schema_builder.add_text_field(
        "id",
        TextOptions::default()
            .set_indexing_options(
                TextFieldIndexing::default()
                    .set_tokenizer("raw")
                    .set_index_option(IndexRecordOption::Basic),
            )
            .set_stored(),
    );

    // add title field
    let title = schema_builder.add_text_field(
        "title",
        TextOptions::default()
            .set_indexing_options(
                TextFieldIndexing::default()
                    .set_tokenizer("lang_ja")
                    .set_index_option(IndexRecordOption::WithFreqsAndPositions),
            )
            .set_stored(),
    );

    // add body field
    let body = schema_builder.add_text_field(
        "body",
        TextOptions::default()
            .set_indexing_options(
                TextFieldIndexing::default()
                    .set_tokenizer("lang_ja")
                    .set_index_option(IndexRecordOption::WithFreqsAndPositions),
            )
            .set_stored(),
    );

    // build schema
    let schema = schema_builder.build();

    // create index on memory
    let index = Index::create_in_ram(schema.clone());

    // Build tokenizer with config file
    let config_file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("./examples")
        .join("lindera.yml");
    let tokenizer = LinderaTokenizer::from_file(config_file.as_path())?;

    // register Lindera tokenizer
    index.tokenizers().register("lang_ja", tokenizer);

    // create index writer
    let mut index_writer = index.writer(50_000_000)?;

    // add document
    index_writer.add_document(doc!(
    id => "1",
    title => "成田国際空港",
    body => "成田国際空港（なりたこくさいくうこう、英: Narita International Airport）は、千葉県成田市南東部から芝山町北部にかけて建設された日本最大の国際拠点空港である。首都圏東部（東京の東60km）に位置している。空港コードはNRT。"
    )).unwrap();

    // add document
    index_writer.add_document(doc!(
    id => "2",
    title => "東京国際空港",
    body => "東京国際空港（とうきょうこくさいくうこう、英語: Tokyo International Airport）は、東京都大田区にある日本最大の空港。通称は羽田空港（はねだくうこう、英語: Haneda Airport）であり、単に「羽田」と呼ばれる場合もある。空港コードはHND。"
    )).unwrap();

    // add document
    index_writer.add_document(doc!(
    id => "3",
    title => "関西国際空港",
    body => "関西国際空港（かんさいこくさいくうこう、英: Kansai International Airport）は大阪市の南西35㎞に位置する西日本の国際的な玄関口であり、関西三空港の一つとして大阪国際空港（伊丹空港）、神戸空港とともに関西エアポート株式会社によって一体運営が行われている。"
    )).unwrap();

    // commit
    index_writer.commit()?;

    // create reader
    let reader = index.reader()?;

    // create searcher
    let searcher = reader.searcher();

    // create querhy parser
    let query_parser = QueryParser::for_index(&index, vec![title, body]);

    // parse query
    let query_str = "ＴＯＫＹＯ";
    let query = query_parser.parse_query(query_str)?;
    println!("Query String: {}", query_str);

    // search
    println!("Parsed Query: {:?}", query);
    let top_docs = searcher.search(&query, &TopDocs::with_limit(10).order_by_score())?;
    println!("Search Result:");
    for (_, doc_address) in top_docs {
        let retrieved_doc: TantivyDocument = searcher.doc(doc_address)?;
        println!("{}", retrieved_doc.to_json(&schema));
    }

    Ok(())
}
```

### Search with dependency pairs

[`examples/dependency_pairs.rs`](examples/dependency_pairs.rs) uses the token filter `japanese_dependency` in search. A Tantivy token holds only the text, the offsets and the position, so the dependencies cannot reach an index through `LinderaTokenizer`. The example calls Lindera itself to make pairs of words from the dependencies, and indexes them in a field of their own. It runs with IPADIC, and with UniDic when its first argument is `unidic` ([With UniDic](#with-unidic)):

- `text`: the text, with `LinderaTokenizer` and the dictionary of the run, in base forms, and with the nouns, the verbs and the adjectives only.
- `pairs`: the pairs of the text, with the `whitespace` tokenizer of Tantivy. Each bunsetsu that depends on another gives A, `<word>><head word>`, and B, `<word>/<particle>><head word>`, from the base form of the head word of each bunsetsu and the particle of the first one: 頭痛を治す gives `頭痛>治す` and `頭痛/を>治す`.

A query finds the documents by its words, with BM25 on `text`, and adds 1.0 to the score of a document for each pair A of the query that the document has, and 2.0 for each pair B. The pairs reorder the documents that have the words, and add no document. The example adds 。 to a query that does not end with one: Lindera 7.1.0 joins a noun at the end of a text to the bunsetsu before it ([lindera/lindera#1499](https://github.com/lindera/lindera/issues/1499)), so 犬が人を噛んだ事件 has the bunsetsu 噛んだ事件 and no pair with 噛む.

```shell
cargo run --example dependency_pairs --features embed-ipadic,embed-dependency-ipadic
```

```text
## Documents
A1 散歩中の犬が通行人を噛んだ。
   bunsetsu: 散歩中の→犬が  犬が→噛んだ。  通行人を→噛んだ。  噛んだ。→(root)
   A: 中>犬 犬>噛む 通行人>噛む
   B: 中/の>犬 犬/が>噛む 通行人/を>噛む
A2 男が警察犬を噛んで逮捕された。
   bunsetsu: 男が→噛んで  警察犬を→噛んで  噛んで→逮捕された。  逮捕された。→(root)
   A: 噛む>逮捕 犬>噛む 男>噛む
   B: 噛む/で>逮捕 犬/を>噛む 男/が>噛む
A3 人が犬を噛むとニュースになる。
   bunsetsu: 人が→噛むと  犬を→噛むと  噛むと→なる。  ニュースに→なる。  なる。→(root)
   A: ニュース>なる 人>噛む 噛む>なる 犬>噛む
   B: ニュース/に>なる 人/が>噛む 噛む/と>なる 犬/を>噛む
A4 犬に噛まれた人が病院に運ばれた。
   bunsetsu: 犬に→噛まれた  噛まれた→人が  人が→運ばれた。  病院に→運ばれた。  運ばれた。→(root)
   A: 人>運ぶ 噛む>人 犬>噛む 病院>運ぶ
   B: 人/が>運ぶ 犬/に>噛む 病院/に>運ぶ
B1 安いホテルが駅の近くに多い。
   bunsetsu: 安い→ホテルが  ホテルが→多い。  駅の→近くに  近くに→多い。  多い。→(root)
   A: ホテル>多い 安い>ホテル 近く>多い 駅>近く
   B: ホテル/が>多い 近く/に>多い 駅/の>近く
B2 駅の近くの安い居酒屋とホテルを紹介する。
   bunsetsu: 駅の→近くの  近くの→居酒屋と  安い→居酒屋と  居酒屋と→紹介する。  ホテルを→紹介する。  紹介する。→(root)
   A: ホテル>紹介 安い>居酒屋 居酒屋>紹介 近く>居酒屋 駅>近く
   B: ホテル/を>紹介 居酒屋/と>紹介 近く/の>居酒屋 駅/の>近く
B3 ホテルは高いが、朝食は安い。
   bunsetsu: ホテルは→高いが、  高いが、→安い。  朝食は→安い。  安い。→(root)
   A: ホテル>高い 朝食>安い 高い>安い
   B: ホテル/は>高い 朝食/は>安い 高い/が>安い
C1 この薬は頭痛を治す効果がある。
   bunsetsu: この→薬は  薬は→ある。  頭痛を→治す  治す→効果が  効果が→ある。  ある。→(root)
   A: この>薬 効果>ある 治す>効果 薬>ある 頭痛>治す
   B: 効果/が>ある 薬/は>ある 頭痛/を>治す
C2 頭痛を素早く治す市販薬の選び方を解説する。
   bunsetsu: 頭痛を→治す  素早く→治す  治す→市販薬の  市販薬の→選び方を  選び方を→解説する。  解説する。→(root)
   A: 治す>薬 素早い>治す 薬>選び方 選び方>解説 頭痛>治す
   B: 薬/の>選び方 選び方/を>解説 頭痛/を>治す
C3 この薬を飲むと頭痛になることがある。
   bunsetsu: この→薬を  薬を→飲むと  飲むと→なることがある。  頭痛に→なることがある。  なることがある。→(root)
   A: この>薬 薬>飲む 頭痛>なる 飲む>なる
   B: 薬/を>飲む 頭痛/に>なる 飲む/と>なる
C4 頭痛は治さずに放置した。薬は嫌いだ。
   bunsetsu: 頭痛は→治さずに  治さずに→放置した。  放置した。→(root)  薬は→嫌いだ。  嫌いだ。→(root)
   A: 治す>放置 薬>嫌い 頭痛>治す
   B: 治す/に>放置 薬/は>嫌い 頭痛/は>治す

## Queries
Q1 犬が人を噛んだ事件。
   bunsetsu: 犬が→噛んだ  人を→噛んだ  噛んだ→事件。  事件。→(root)
   words: 犬 人 噛む 事件
   A: 人>噛む 噛む>事件 犬>噛む
   B: 人/を>噛む 犬/が>噛む
   by the words    with the pairs
   1. A3  3.77    1. A3  5.77  人>噛む 犬>噛む
   2. A4  3.28    2. A1  5.09  犬>噛む 犬/が>噛む
   3. A1  2.09    3. A4  4.28  犬>噛む
   4. A2  1.82    4. A2  2.82  犬>噛む
Q2 駅に近い安いホテル。
   bunsetsu: 駅に→近い  近い→ホテル。  安い→ホテル。  ホテル。→(root)
   words: 駅 近い 安い ホテル
   A: 安い>ホテル 近い>ホテル 駅>近い
   B: 駅/に>近い
   by the words    with the pairs
   1. B1  4.30    1. B1  5.30  安い>ホテル
   2. B2  3.75    2. B2  3.75
   3. B3  2.84    3. B3  2.84
Q3 頭痛を治す薬。
   bunsetsu: 頭痛を→治す  治す→薬。  薬。→(root)
   words: 頭痛 治す 薬
   A: 治す>薬 頭痛>治す
   B: 頭痛/を>治す
   by the words    with the pairs
   1. C1  3.41    1. C2  6.79  治す>薬 頭痛>治す 頭痛/を>治す
   2. C4  3.17    2. C1  6.41  頭痛>治す 頭痛/を>治す
   3. C2  2.79    3. C4  4.17  頭痛>治す
   4. C3  1.95    4. C3  1.95
```

How to read it:

- Q3 is the case the pairs are for. C2, 頭痛を素早く治す市販薬の選び方を解説する, is third by the words and first with the pairs `治す>薬`, `頭痛>治す` and `頭痛/を>治す`. C3, この薬を飲むと頭痛になることがある, has the words and none of the pairs.
- Q1 shows that A does not tell the roles apart. A3, 人が犬を噛むとニュースになる, where a man bites a dog, stays first with the two pairs A `人>噛む` and `犬>噛む`, and no pair B. A1, where a dog bites a passer-by, rises from third to second with `犬>噛む` and `犬/が>噛む`. This is why B weighs more than A.
- In Q2, only B1 gets a pair, `安い>ホテル`. The query has 近い, an adjective, and the documents have 近く, a noun.

The limits, as the output shows them:

- The head word of a compound is its last word: 警察犬 gives 犬 (A2), and 市販薬 gives 薬 (C2).
- A relative clause and the passive do not give the pair of the subject or the object: 噛まれた人 gives `噛む>人`, and 犬に噛まれた gives `犬/に>噛む` (A4).
- Negation is not told apart: 頭痛は治さずに gives `頭痛>治す` (C4), which Q3 boosts.
- Coordination is not either: in 安い居酒屋とホテル, 安い depends on 居酒屋 only (B2).
- A relation of two steps is not a pair: 駅の近くに多い gives `駅>近く` and `近く>多い` (B1), and no pair of 駅 and 多い.
- Paraphrases do not match: 通行人 in A1 is not 人 in Q1.
- The analysis is not always right: from plain text, the model for IPADIC gives the right head for 84% to 86% of the bunsetsu (the section "Accuracy" of the [parsing docs of Lindera](https://github.com/lindera/lindera/blob/v7.1.0/docs/src/lindera-dependency/parsing.md#accuracy)).

#### With UniDic

```shell
cargo run --example dependency_pairs --features embed-unidic,embed-dependency-unidic -- unidic
```

The code is the same with both dictionaries, but for the parts of speech of the content words. The base form of UniDic is in the column `orthographic_base_form`, which the example reads as `JapaneseBaseFormTokenFilter` does for the field `text`. UniDic gives a first level of their own to some words that IPADIC tags under the nouns, the verbs and the adjectives, and the field `text` keeps them too: 代名詞 (名詞,代名詞 in IPADIC), 形状詞 (名詞,形容動詞語幹) and 接尾辞 (名詞,接尾, 形容詞,接尾 and 動詞,接尾), such as 薬 in 市販薬.

The pairs of the documents are those of IPADIC but in two documents. UniDic cuts 通行人 into 通行 and 人, and 選び方 into 選び and 方, and the head word of each is its last part, a suffix (接尾辞):

- A1 has `人>噛む` and `人/を>噛む` in place of `通行人>噛む` and `通行人/を>噛む`.
- C2 has `薬>方`, `方>解説`, `薬/の>方` and `方/を>解説` in place of `薬>選び方`, `選び方>解説`, `薬/の>選び方` and `選び方/を>解説`.

The part of the output on the queries:

```text
## Queries
Q1 犬が人を噛んだ事件。
   bunsetsu: 犬が→噛んだ  人を→噛んだ  噛んだ→事件。  事件。→(root)
   words: 犬 人 噛む 事件
   A: 人>噛む 噛む>事件 犬>噛む
   B: 人/を>噛む 犬/が>噛む
   by the words    with the pairs
   1. A3  3.39    1. A1  9.15  人>噛む 犬>噛む 人/を>噛む 犬/が>噛む
   2. A4  3.39    2. A3  5.39  人>噛む 犬>噛む
   3. A1  3.15    3. A4  4.39  犬>噛む
   4. A2  1.94    4. A2  2.94  犬>噛む
Q2 駅に近い安いホテル。
   bunsetsu: 駅に→近い  近い→安い  安い→ホテル。  ホテル。→(root)
   words: 駅 近い 安い ホテル
   A: 安い>ホテル 近い>安い 駅>近い
   B: 駅/に>近い
   by the words    with the pairs
   1. B1  4.28    1. B1  5.28  安い>ホテル
   2. B2  3.72    2. B2  3.72
   3. B3  2.83    3. B3  2.83
Q3 頭痛を治す薬。
   bunsetsu: 頭痛を→治す  治す→薬。  薬。→(root)
   words: 頭痛 治す 薬
   A: 治す>薬 頭痛>治す
   B: 頭痛/を>治す
   by the words    with the pairs
   1. C1  3.39    1. C2  6.61  治す>薬 頭痛>治す 頭痛/を>治す
   2. C4  3.15    2. C1  6.39  頭痛>治す 頭痛/を>治す
   3. C2  2.61    3. C4  4.15  頭痛>治す
   4. C3  1.94    4. C3  1.94
```

How it differs from IPADIC:

- In Q1, A1, where a dog bites a passer-by, is first with four of the pairs of the query, as 人 is the head word of 通行人. With IPADIC, A3, where a man bites a dog, stays first.
- By the words, A3 and A4 have the same score in Q1, and are in the order they were added to the index. The example writes the index on one thread, so that this order does not change from run to run.
- In Q2, 近い depends on 安い rather than on ホテル, so the query has `近い>安い` in place of `近い>ホテル`. B1 still gets `安い>ホテル` only.
- Q3 has the same order as with IPADIC. Without 。, UniDic also joins the noun at the end to the bunsetsu before it: 頭痛を治す薬 has the bunsetsu 治す薬 and the pairs `頭痛>薬` and `頭痛/を>薬`, which no document has.

From the morphemes, the model for `unidic` gives the right head for 84.88% to 85.93% of the bunsetsu, about as the model for IPADIC does (the section "With UniDic" of the [parsing docs of Lindera](https://github.com/lindera/lindera/blob/v7.1.0/docs/src/lindera-dependency/parsing.md#with-unidic)). UniDic CWJ and UniDic CSJ have the columns of UniDic, so the same code should run with them, but the example does not take them and they were not tried: their archives are 744 MB and 758 MB.

## API reference

The API reference is available. Please see following URL:

- [lindera-tantivy](https://docs.rs/lindera-tantivy)
