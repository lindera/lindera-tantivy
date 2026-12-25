# Lindera tokenizer for Tantivy

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

[Lindera](https://github.com/lindera/lindera) Tokenizer for [Tantivy](https://github.com/tantivy-search/tantivy).

## Usage

Make sure you have activated the required dictionaries for the 　Lindera in Cargo.toml.
The following example enables IPADIC.

```toml
[dependencies]
lindera = "7.4.2"
lindera-tantivy = { version = "7.4.2", features = ["embed-ipadic"] }
```

### Features

Each feature turns on the feature of the same name of Lindera.

- Dictionaries to embed: `embed-ipadic`, `embed-ipadic-neologd`, `embed-unidic`, `embed-unidic-cwj`, `embed-unidic-csj`, `embed-sudachidict`, `embed-jumandic`, `embed-ko-dic`, `embed-cc-cedict` and `embed-jieba`. One binary cannot embed all of them.
- The token filter `japanese_dependency`: `dependency`, with the model given as a file, and `embed-dependency-ipadic`, `embed-dependency-unidic`, `embed-dependency-unidic-cwj` and `embed-dependency-unidic-csj`, with the model embedded. The filter alone puts nothing of its result in an index; after it, the token filter `japanese_dependency_pair` of Lindera gives pairs of words to index ([Search with dependency pairs](#search-with-dependency-pairs)).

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

[`examples/dependency_pairs.rs`](examples/dependency_pairs.rs) uses the token filter `japanese_dependency` in search, and compares five ways to query the same index, three with the words alone and two with the pairs. [lindera-sqlite](https://github.com/lindera/lindera-sqlite#search-with-dependency-pairs) has an example of the same kind on SQLite, with the same documents and queries.

A Tantivy token holds only the text, the offsets and the position, so the dependencies themselves cannot reach an index. The token filter `japanese_dependency_pair` of Lindera (from 7.2.0 on) makes terms of them: after `japanese_dependency`, it replaces the tokens of a text with one token for each bunsetsu that depends on another, a pair of its word and the word of the bunsetsu it depends on. The word of a bunsetsu is the base form of its head word. `LinderaTokenizer` with the two filters is the tokenizer of a field of pairs, and a document has its text as it is in each field. The example has three fields, and runs with IPADIC, and with UniDic when its first argument is `unidic` ([With UniDic](#with-unidic)):

- `text`: the text, with `LinderaTokenizer` and the dictionary of the run, in base forms, and with the nouns, the verbs and the adjectives only.
- `pairs_a`: the pairs A, `<word>><head word>`, of `japanese_dependency_pair` with `form: word`: 頭痛を治す gives `頭痛>治す`.
- `pairs_b`: the pairs B, `<word>/<particle>><head word>`, of `form: word_particle`, with the particle of the bunsetsu that depends: 頭痛を治す gives `頭痛/を>治す`. A bunsetsu without a particle gives no pair B.

The words and the pairs of a query are the tokens that `Index::tokenizer_for_field` gives for it. Each pair of a query is taken once, since a text that has a pair twice gives it twice, and each pair is a `TermQuery`. `QueryParser` does not fit a field of pairs: it makes a phrase of a text that gives two pairs or more, which a field without positions refuses.

A Lindera configuration file makes the tokenizer of a field of pairs too, with `LinderaTokenizer::from_file`. This one is `tests/fixtures/japanese_dependency_pair.yml` without its comments, which a test loads:

```yaml
segmenter:
  mode: "normal"
  dictionary: "embedded://ipadic"

token_filters:
  - kind: "japanese_dependency"
    args:
      model: "embedded://ipadic"
  - kind: "japanese_dependency_pair"
    args:
      form: "word_particle"
```

`japanese_dependency_pair` reads what `japanese_dependency` wrote on the tokens. Without `japanese_dependency` before it, the filter returns an error for a text that has a token, and `LinderaTokenizer` panics on it, since a Tantivy tokenizer cannot return an error. In an index, `add_document` returns `Ok`, the thread that indexes the document panics, and `commit` returns only "An error occurred in a thread": the message of the filter is in the output of the panic only.

The 20 documents are in a group for each query, and the output gives what each query looks for on its line `intent`: A for Q1 犬が人を噛んだ, a dog that bites a person, the dog being the subject; B for Q2 駅に近いホテル, a hotel that is near the station; and C for Q3 頭痛を治す薬, a medicine that cures a headache. A group has the text of its query, the same meaning in another word order, and the words of the query in other relations, or some of them, so that the ways find different documents:

- A1 to A8: the text of Q1, another word order, the roles reversed, a relative clause, the passive, every word in another event, no 犬, and 犬 alone.
- B1 to B6: the text of Q2, another word order, every word with 近い on another word, 近く in place of 近い, no ホテル, and ホテル alone.
- C1 to C6: the text of Q3, another word order, a means, the negation, every word in another relation, and 効く in place of 治す.

The five ways, each with its heading in the output, which says what it is for, and the query of Q1:

| Way | Query of Q1 | Documents found |
| --- | --- | --- |
| OR: every document on the subject | A `BooleanQuery` of a `TermQuery` on `text` for 犬, 人 and 噛む, each with `Occur::Should` | Those with any of the words |
| AND: every word, in any relation | The same with `Occur::Must` | Those with all of them |
| Phrase: the text of the query itself | `QueryParser` on `text` with `"犬が人を噛んだ"`, which gives a `PhraseQuery` of 犬 at 0, 人 at 2 and 噛む at 4 | Those with the words in the order of the query, at its distances |
| OR + pairs: the same relations first | OR with `Occur::Must`, and with `Occur::Should` a `ConstScoreQuery` for each pair of the query: 0.25 for `人>噛む` and `犬>噛む` on `pairs_a`, and 0.5 for `人/を>噛む` and `犬/が>噛む` on `pairs_b` | Those of OR, with 0.25 added to the score for each pair A of the query that a document has, and 0.5 for each pair B ([Measuring the weights](#measuring-the-weights)) |
| OR, a pair B: only the documents where a word has the role of the query | OR with `Occur::Must`, and with `Occur::Must` a `ConstScoreQuery` with the score 0 of the pairs B of the query, `人/を>噛む` and `犬/が>噛む`, each with `Occur::Should` | Those of OR that have a pair B of the query: a word of the query with its particle and its head |

Each way but OR + pairs scores a document by BM25 of its words in `text`. The documents of the same score are in the order they were added: the example writes the index on one thread, which keeps that order from run to run.

The filters of `text` drop the tokens that are not content words, and the tokens left keep their positions: 犬が人を噛んだ has 犬 at 0, 人 at 2 and 噛む at 4. So the phrase finds the words of the query at the distances that they have in the query. 市販の薬 (市販 at 0 and 薬 at 2) does not find 市販薬の (市販 and 薬 next to each other), which the phrase of FTS5 in lindera-sqlite finds: FTS5 leaves no gap for a dropped token. A `PhraseQuery` of the words next to each other (`PhraseQuery::new`) finds 市販薬の for 市販の薬, and no document for the three queries here.

lindera-sqlite groups the tokens of a text into bunsetsu itself to make the pairs, and makes its FTS5 queries of the strings of the bunsetsu, so its output has the bunsetsu of each text. Here, `japanese_dependency_pair` makes the pairs in the tokenizers of the fields, and the queries are made of the words of `text`, so the output has no bunsetsu.

```shell
cargo run --example dependency_pairs --features embed-ipadic,embed-dependency-ipadic
```

```text
## Documents
A1 犬が人を噛んだ。
   A: 人>噛む 犬>噛む
   B: 人/を>噛む 犬/が>噛む
A2 人を犬が噛んだ。
   A: 人>噛む 犬>噛む
   B: 人/を>噛む 犬/が>噛む
A3 人が犬を噛んだ。
   A: 人>噛む 犬>噛む
   B: 人/が>噛む 犬/を>噛む
A4 犬が噛んだ人が病院に運ばれた。
   A: 人>運ぶ 噛む>人 犬>噛む 病院>運ぶ
   B: 人/が>運ぶ 犬/が>噛む 病院/に>運ぶ
A5 人が犬に噛まれた。
   A: 人>噛む 犬>噛む
   B: 人/が>噛む 犬/に>噛む
A6 犬と遊んだ人が猫に噛まれた。
   A: 人>噛む 犬>遊ぶ 猫>噛む 遊ぶ>人
   B: 人/が>噛む 犬/と>遊ぶ 猫/に>噛む
A7 猫が人を噛んだ。
   A: 人>噛む 猫>噛む
   B: 人/を>噛む 猫/が>噛む
A8 犬が吠えた。
   A: 犬>吠える
   B: 犬/が>吠える
B1 駅に近いホテルに泊まった。
   A: ホテル>泊まる 近い>ホテル 駅>近い
   B: ホテル/に>泊まる 駅/に>近い
B2 そのホテルは駅に近い。
   A: その>ホテル ホテル>近い 駅>近い
   B: ホテル/は>近い 駅/に>近い
B3 駅から遠いが海に近いホテルだ。
   A: 海>近い 近い>ホテル 遠い>近い 駅>遠い
   B: 海/に>近い 遠い/が>近い 駅/から>遠い
B4 駅の近くのホテルを探した。
   A: ホテル>探す 近く>ホテル 駅>近く
   B: ホテル/を>探す 近く/の>ホテル 駅/の>近く
B5 駅に近い公園で遊んだ。
   A: 公園>遊ぶ 近い>公園 駅>近い
   B: 公園/で>遊ぶ 駅/に>近い
B6 ホテルの朝食がおいしい。
   A: ホテル>朝食 朝食>おいしい
   B: ホテル/の>朝食 朝食/が>おいしい
C1 頭痛を治す薬を買った。
   A: 治す>薬 薬>買う 頭痛>治す
   B: 薬/を>買う 頭痛/を>治す
C2 この薬は頭痛を治す。
   A: この>薬 薬>治す 頭痛>治す
   B: 薬/は>治す 頭痛/を>治す
C3 薬で頭痛を治した。
   A: 薬>治す 頭痛>治す
   B: 薬/で>治す 頭痛/を>治す
C4 頭痛は治さずに放置した。薬は嫌いだ。
   A: 治す>放置 薬>嫌い 頭痛>治す
   B: 治す/に>放置 薬/は>嫌い 頭痛/は>治す
C5 この薬を飲むと頭痛になることがある。
   A: この>薬 薬>飲む 頭痛>なる 飲む>なる
   B: 薬/を>飲む 頭痛/に>なる 飲む/と>なる
C6 頭痛に効く薬を探した。
   A: 効く>薬 薬>探す 頭痛>効く
   B: 薬/を>探す 頭痛/に>効く

## Queries
Q1 犬が人を噛んだ
   intent: a dog bites a person (the dog is the subject)
   words: 犬 人 噛む
   A: 人>噛む 犬>噛む
   B: 人/を>噛む 犬/が>噛む
   [OR: every document on the subject] BooleanQuery(Should 犬, Should 人, Should 噛む)
      1.  3.43  A1 犬が人を噛んだ。
      2.  3.43  A2 人を犬が噛んだ。
      3.  3.43  A3 人が犬を噛んだ。
      4.  3.07  A5 人が犬に噛まれた。
      5.  2.55  A4 犬が噛んだ人が病院に運ばれた。
      6.  2.55  A6 犬と遊んだ人が猫に噛まれた。
      7.  2.28  A7 猫が人を噛んだ。
      8.  1.29  A8 犬が吠えた。
   [AND: every word, in any relation] BooleanQuery(Must 犬, Must 人, Must 噛む)
      1.  3.43  A1 犬が人を噛んだ。
      2.  3.43  A2 人を犬が噛んだ。
      3.  3.43  A3 人が犬を噛んだ。
      4.  3.07  A5 人が犬に噛まれた。
      5.  2.55  A4 犬が噛んだ人が病院に運ばれた。
      6.  2.55  A6 犬と遊んだ人が猫に噛まれた。
   [phrase: the text of the query itself] PhraseQuery(犬@0 人@2 噛む@4)
      1.  3.43  A1 犬が人を噛んだ。
   [OR + pairs: the same relations first; +0.25 a pair A, +0.5 a pair B]
      1.  4.93  A1 犬が人を噛んだ。  (人>噛む 犬>噛む 人/を>噛む 犬/が>噛む)
      2.  4.93  A2 人を犬が噛んだ。  (人>噛む 犬>噛む 人/を>噛む 犬/が>噛む)
      3.  3.93  A3 人が犬を噛んだ。  (人>噛む 犬>噛む)
      4.  3.57  A5 人が犬に噛まれた。  (人>噛む 犬>噛む)
      5.  3.30  A4 犬が噛んだ人が病院に運ばれた。  (犬>噛む 犬/が>噛む)
      6.  3.03  A7 猫が人を噛んだ。  (人>噛む 人/を>噛む)
      7.  2.80  A6 犬と遊んだ人が猫に噛まれた。  (人>噛む)
      8.  1.29  A8 犬が吠えた。
   [OR, a pair B: only the documents where a word has the role of the query (人/を>噛む, 犬/が>噛む)]
      1.  3.43  A1 犬が人を噛んだ。  (人>噛む 犬>噛む 人/を>噛む 犬/が>噛む)
      2.  3.43  A2 人を犬が噛んだ。  (人>噛む 犬>噛む 人/を>噛む 犬/が>噛む)
      3.  2.55  A4 犬が噛んだ人が病院に運ばれた。  (犬>噛む 犬/が>噛む)
      4.  2.28  A7 猫が人を噛んだ。  (人>噛む 人/を>噛む)
Q2 駅に近いホテル
   intent: a hotel that is near the station
   words: 駅 近い ホテル
   A: 近い>ホテル 駅>近い
   B: 駅/に>近い
   [OR: every document on the subject] BooleanQuery(Should 駅, Should 近い, Should ホテル)
      1.  4.68  B2 そのホテルは駅に近い。
      2.  4.20  B1 駅に近いホテルに泊まった。
      3.  3.81  B3 駅から遠いが海に近いホテルだ。
      4.  2.87  B5 駅に近い公園で遊んだ。
      5.  2.67  B4 駅の近くのホテルを探した。
      6.  1.49  B6 ホテルの朝食がおいしい。
   [AND: every word, in any relation] BooleanQuery(Must 駅, Must 近い, Must ホテル)
      1.  4.68  B2 そのホテルは駅に近い。
      2.  4.20  B1 駅に近いホテルに泊まった。
      3.  3.81  B3 駅から遠いが海に近いホテルだ。
   [phrase: the text of the query itself] PhraseQuery(駅@0 近い@2 ホテル@3)
      1.  4.20  B1 駅に近いホテルに泊まった。
   [OR + pairs: the same relations first; +0.25 a pair A, +0.5 a pair B]
      1.  5.43  B2 そのホテルは駅に近い。  (駅>近い 駅/に>近い)
      2.  5.20  B1 駅に近いホテルに泊まった。  (近い>ホテル 駅>近い 駅/に>近い)
      3.  4.06  B3 駅から遠いが海に近いホテルだ。  (近い>ホテル)
      4.  3.62  B5 駅に近い公園で遊んだ。  (駅>近い 駅/に>近い)
      5.  2.67  B4 駅の近くのホテルを探した。
      6.  1.49  B6 ホテルの朝食がおいしい。
   [OR, a pair B: only the documents where a word has the role of the query (駅/に>近い)]
      1.  4.68  B2 そのホテルは駅に近い。  (駅>近い 駅/に>近い)
      2.  4.20  B1 駅に近いホテルに泊まった。  (近い>ホテル 駅>近い 駅/に>近い)
      3.  2.87  B5 駅に近い公園で遊んだ。  (駅>近い 駅/に>近い)
Q3 頭痛を治す薬
   intent: a medicine that cures a headache
   words: 頭痛 治す 薬
   A: 治す>薬 頭痛>治す
   B: 頭痛/を>治す
   [OR: every document on the subject] BooleanQuery(Should 頭痛, Should 治す, Should 薬)
      1.  4.31  C2 この薬は頭痛を治す。
      2.  4.31  C3 薬で頭痛を治した。
      3.  3.87  C1 頭痛を治す薬を買った。
      4.  3.21  C4 頭痛は治さずに放置した。薬は嫌いだ。
      5.  2.33  C6 頭痛に効く薬を探した。
      6.  1.93  C5 この薬を飲むと頭痛になることがある。
   [AND: every word, in any relation] BooleanQuery(Must 頭痛, Must 治す, Must 薬)
      1.  4.31  C2 この薬は頭痛を治す。
      2.  4.31  C3 薬で頭痛を治した。
      3.  3.87  C1 頭痛を治す薬を買った。
      4.  3.21  C4 頭痛は治さずに放置した。薬は嫌いだ。
   [phrase: the text of the query itself] PhraseQuery(頭痛@0 治す@2 薬@3)
      1.  3.87  C1 頭痛を治す薬を買った。
   [OR + pairs: the same relations first; +0.25 a pair A, +0.5 a pair B]
      1.  5.06  C2 この薬は頭痛を治す。  (頭痛>治す 頭痛/を>治す)
      2.  5.06  C3 薬で頭痛を治した。  (頭痛>治す 頭痛/を>治す)
      3.  4.87  C1 頭痛を治す薬を買った。  (治す>薬 頭痛>治す 頭痛/を>治す)
      4.  3.46  C4 頭痛は治さずに放置した。薬は嫌いだ。  (頭痛>治す)
      5.  2.33  C6 頭痛に効く薬を探した。
      6.  1.93  C5 この薬を飲むと頭痛になることがある。
   [OR, a pair B: only the documents where a word has the role of the query (頭痛/を>治す)]
      1.  4.31  C2 この薬は頭痛を治す。  (頭痛>治す 頭痛/を>治す)
      2.  4.31  C3 薬で頭痛を治した。  (頭痛>治す 頭痛/を>治す)
      3.  3.87  C1 頭痛を治す薬を買った。  (治す>薬 頭痛>治す 頭痛/を>治す)
```

How to read it:

- OR finds every document with a word of the query, down to A8 犬が吠えた and B6 ホテルの朝食がおいしい.
- AND drops the documents without a word of the query: A7 and A8, B4 to B6, C5 and C6. It keeps the documents that have every word in another relation: A3, where a man bites a dog, A5 and A6, B3, a hotel near the sea and far from the station, and C4, which does not cure.
- The phrase finds the text of the query alone: A1, B1 and C1. The same meaning in another word order, A2, B2 and C2, is not a phrase.
- OR + pairs, with the weights measured on JQaRA, moves few documents: a pair is worth less than a word. It sets A1 and A2, with the four pairs of Q1, above A3, where a man bites a dog: the three have the same words and the same score by them, and A3 has the pairs A alone, as B tells the subject from the object. B1, with the three pairs of Q2, comes nearer to B2, whose `ホテル>近い` is not the `近い>ホテル` of Q2, and C1, with the three pairs of Q3, nearer to C2 and C3, but each stays where the words put it. A7 passes A6 with `人/を>噛む`.
- OR, a pair B keeps the documents in which a word has the particle of the query and the same head: it drops A3, A5, the passive, and C4, whose 頭痛 has は, and keeps A7 and B5, which do not have every word.

The limits, as the output shows them:

- The passive gives other pairs: A5 人が犬に噛まれた, the event of Q1, has `犬/に>噛む` and `人/が>噛む`, so OR, a pair B drops it, and OR + pairs gives it the pairs A alone, as to A3.
- The pairs A do not tell negation apart: C4 頭痛は治さずに has `頭痛>治す`, which OR + pairs adds to its score.
- A pair does not need the other words of the query: A7 猫が人を噛んだ, without 犬, passes A6, which has every word, with OR + pairs.
- How far a pair moves a document depends on how high the words score, and that depends on the engine and on the documents. The weights here are those measured with Tantivy on JQaRA. lindera-sqlite adds 1 for a pair A and 0.05 for a pair B, the weights that it measured with FTS5 on JQaRA, with which A7, without 犬, stays below A6.
- Other words of the same meaning do not match: 近く in B4 is not 近い, and 効く in C6 is not 治す. Only OR, and OR + pairs without a pair, find them.
- The analysis is not always right: from the morphemes, the model for IPADIC gives the right head for 84.72% to 86.11% of the bunsetsu (the section "Accuracy" of the [parsing docs of Lindera](https://github.com/lindera/lindera/blob/v7.4.2/docs/src/lindera-dependency/parsing.md#accuracy)).

#### Measuring the weights

The weights of the pairs, 0.25 for a pair A and 0.5 for a pair B, are measured on [JQaRA](https://huggingface.co/datasets/hotchpotch/JQaRA), a set of Japanese quiz questions, each with candidate passages of Wikipedia judged relevant when they have the answer. Its questions come from [JAQKET](https://sites.google.com/view/project-aio/dataset) (CC BY-SA 4.0), and its passages from Wikipedia (CC BY-SA 4.0 or GFDL). The program in [`eval/`](eval/src/main.rs), a Cargo project of its own whose tests CI runs on Linux alone, measures them:

- As the evaluator of JQaRA does, it ranks the candidates of each question among themselves, each as its title and its text, in an index of its own with the fields of the example, with IPADIC: 1,667 questions with 100 candidates each in the split test, and 1,737 with 50 in the split dev.
- A candidate without a word of the question ranks last, as the example does not find it. Candidates of the same score are in the order of a hash of their ID: JQaRA lists the relevant ones near the top.
- It compares four ways: the words alone; the words plus a constant for each pair, as the example; the words plus the BM25 of the pairs times a weight; and the words times 1 plus a weight for each pair.
- For each way, the weights for the pairs A and B with the best nDCG@10 on dev, each among six values, are measured on test. p is that of a paired randomization test of the nDCG@10 of each question against the words alone, with 10,000 rounds.
- The pairs come from the analysis of the dependencies of Lindera, so the rows with the pairs change with its version: the table is that of Lindera 7.4.2. With Lindera 7.2.0, the pairs of some candidates differed (17,181 candidates of test had a pair A of their question, against 17,192 with 7.4.2), and so did the four rows with the pairs.

| Way | Weights | nDCG@10 on dev | nDCG@10 on test | MRR@10 on test | p |
| --- | --- | --- | --- | --- | --- |
| Words alone | - | 0.7681 | 0.4848 | 0.7326 | - |
| Words + constant per pair | A 0.25, B 0.5 | 0.7688 | 0.4872 | 0.7366 | 0.0051 |
| Words + weight × BM25 of the pairs | A 0, B 0.1 | 0.7686 | 0.4862 | 0.7354 | 0.0178 |
| Words × (1 + weight per pair) | A 0, B 0.1 | 0.7689 | 0.4871 | 0.7367 | 0.0104 |
| Words + constant per pair, the former weights of the example | A 1, B 2 | - | 0.4825 | 0.7319 | 0.2859 |

With small weights, the pairs raise nDCG@10 on test by 0.0024 over the words alone, and the pairs B do more than the pairs A, whose weight is 0 in two of the ways. The former weights of the example, 1.0 and 2.0, lowered it by 0.0023, which the test does not tell from chance. A constant for each pair, the simplest of the ways, does as well as the others. The words alone give 0.4848, where the card of JQaRA gives 0.458 for its BM25, which takes every token: the field `text` keeps the content words in their base forms. The relevant passages of JQaRA are those with the answer of a question, not those that state the relations of the question, so these numbers tell how much the pairs help to find the answers of quiz questions.

Run it with the two files of JQaRA. It takes about 35 seconds on a machine with 32 cores:

```shell
curl -LO https://huggingface.co/datasets/hotchpotch/JQaRA/resolve/main/data/dev-00000-of-00001.parquet
curl -LO https://huggingface.co/datasets/hotchpotch/JQaRA/resolve/main/data/test-00000-of-00001.parquet
cargo run --release --manifest-path eval/Cargo.toml -- dev-00000-of-00001.parquet test-00000-of-00001.parquet
```

#### With UniDic

```shell
cargo run --example dependency_pairs --features embed-unidic,embed-dependency-unidic -- unidic
```

The code is the same with both dictionaries, but for the parts of speech of the content words. The base form of UniDic is in the column `orthographic_base_form`, which `japanese_dependency_pair` reads as `JapaneseBaseFormTokenFilter` does for the field `text`. UniDic gives a first level of their own to some words that IPADIC tags under the nouns, the verbs and the adjectives, and the field `text` keeps them too: 代名詞 (名詞,代名詞 in IPADIC), 形状詞 (名詞,形容動詞語幹) and 接尾辞 (名詞,接尾, 形容詞,接尾 and 動詞,接尾).

With these documents, the words of the queries and the pairs are those of IPADIC, and each way finds the same documents in the same order. The scores differ: the field `text` keeps れる of 噛まれた and 運ばれた with IPADIC, and leaves it out with UniDic, so A4, A5 and A6 are shorter, and their words score higher. A5 人が犬に噛まれた then has the score of A1 to A3 by the words, and with OR + pairs that of A3, after which it stays, as it was added after A3:

```text
   [OR + pairs: the same relations first; +0.25 a pair A, +0.5 a pair B]
      1.  4.88  A1 犬が人を噛んだ。  (人>噛む 犬>噛む 人/を>噛む 犬/が>噛む)
      2.  4.88  A2 人を犬が噛んだ。  (人>噛む 犬>噛む 人/を>噛む 犬/が>噛む)
      3.  3.88  A3 人が犬を噛んだ。  (人>噛む 犬>噛む)
      4.  3.88  A5 人が犬に噛まれた。  (人>噛む 犬>噛む)
      5.  3.49  A4 犬が噛んだ人が病院に運ばれた。  (犬>噛む 犬/が>噛む)
      6.  3.00  A7 猫が人を噛んだ。  (人>噛む 人/を>噛む)
      7.  2.99  A6 犬と遊んだ人が猫に噛まれた。  (人>噛む)
      8.  1.28  A8 犬が吠えた。
```

From the morphemes, the model for `unidic` gives the right head for 84.81% to 86.00% of the bunsetsu, about as the model for IPADIC does (the section "With UniDic" of the [parsing docs of Lindera](https://github.com/lindera/lindera/blob/v7.4.2/docs/src/lindera-dependency/parsing.md#with-unidic)). UniDic CWJ and UniDic CSJ have the columns of UniDic, so the same code should run with them, but the example does not take them and they were not tried: their archives are 744 MB and 758 MB.

## Search Wikinews in a web application

[`examples/wikinews/`](examples/wikinews/README.md) is a small web application: it puts the articles of the Japanese Wikinews into a Tantivy index with `LinderaTokenizer`, and searches them from a page in a browser, by keywords, by vectors, and by the hybrid of the two, with a switch that adds the dependency pairs of the query to the ranking of the keywords. It is a Cargo project of its own whose tests CI runs on Linux alone, and it downloads the articles, the dictionary and the models that it needs. [lindera-sqlite](https://github.com/lindera/lindera-sqlite/tree/main/examples/wikinews) has the same application on SQLite.

```shell
cargo run --release --manifest-path examples/wikinews/Cargo.toml --bin index
cargo run --release --manifest-path examples/wikinews/Cargo.toml --bin server
```

## API reference

The API reference is available. Please see following URL:

- [lindera-tantivy](https://docs.rs/lindera-tantivy)
