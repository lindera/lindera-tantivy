# Other Dictionaries

The examples for the other dictionaries are the program of the [Quick Start](quickstart.md), with another dictionary, and, for Korean and Chinese, articles and a query in the language:

| Example | Dictionary | Name of the tokenizer | Query |
| --- | --- | --- | --- |
| [`examples/unidic.rs`](https://github.com/lindera/lindera-tantivy/blob/main/examples/unidic.rs) | `embedded://unidic` | `lang_ja` | 東京 |
| [`examples/ko-dic.rs`](https://github.com/lindera/lindera-tantivy/blob/main/examples/ko-dic.rs) | `embedded://ko-dic` | `lang_ko` | 도쿄 |
| [`examples/cc-cedict.rs`](https://github.com/lindera/lindera-tantivy/blob/main/examples/cc-cedict.rs) | `embedded://cc-cedict` | `lang_zh` | 東京 |

Each needs the feature of its dictionary. The other dictionaries of [Installation](installation.md) are loaded in the same way, with their names: `embedded://ipadic-neologd`, `embedded://unidic-cwj`, `embedded://unidic-csj`, `embedded://sudachidict`, `embedded://jumandic` and `embedded://jieba`.

## UniDic

```shell
cargo run --example unidic --features embed-unidic
```

```text
Query String: 東京
Search Result:
{"body":["東京国際空港（とうきょうこくさいくうこう、英語: Tokyo International Airport）は、東京都大田区にある日本最大の空港。通称は羽田空港（はねだくうこう、英語: Haneda Airport）であり、単に「羽田」と呼ばれる場合もある。空港コードはHND。"],"id":["2"],"title":["東京国際空港"]}
{"body":["成田国際空港（なりたこくさいくうこう、英: Narita International Airport）は、千葉県成田市南東部から芝山町北部にかけて建設された日本最大の国際拠点空港である。首都圏東部（東京の東60km）に位置している。空港コードはNRT。"],"id":["1"],"title":["成田国際空港"]}
```

The documents and the query are those of the Quick Start, and so is the result.

## ko-dic

```shell
cargo run --example ko-dic --features embed-ko-dic
```

```text
Query String: 도쿄
Search Result:
{"body":["도쿄국제공항(일본어: 東京国際空港、とうきょうこくさいくうこう, 영어: Tokyo International Airport)은 일본 도쿄도 오타구에 있는 공항이다. 보통 이 일대의 옛 지명을 본뜬 하네다 공항(일본어: 羽田空港, 영어: Haneda Airport)이라고 불린다."],"id":["2"],"title":["도쿄 국제공항"]}
{"body":["나리타 국제공항(일본어: 成田国際空港, 영어: Narita International Airport, IATA: NRT, ICAO: RJAA)은 일본 지바현 나리타시에 위치한 국제공항으로, 도쿄도 도심에서 동북쪽으로 약 62km 떨어져 있다."],"id":["1"],"title":["나리타 국제공항"]}
```

## CC-CEDICT

```shell
cargo run --example cc-cedict --features embed-cc-cedict
```

```text
Query String: 東京
Search Result:
{"body":["東京國際機場（日语：東京国際空港／とうきょうこくさいくうこう Tōkyō Kokusai Kūkō */?；IATA代码：HND；ICAO代码：RJTT）是位於日本東京都大田區的機場，因座落於羽田地區而通稱為羽田機場（羽田空港／はねだくうこう Haneda Kūkō），啟用於1931年8月25日，與成田國際機場並列為東京兩大聯外機場。"],"id":["2"],"title":["東京國際機場"]}
{"body":["成田國際機場（日语：成田国際空港／なりたこくさいくうこう Narita Kokusai Kūkō */?；IATA代码：NRT；ICAO代码：RJAA），通稱成田機場（成田空港），原名新東京國際機場（新東京国際空港／しんとうきょうこくさいくうこう Shin-Tōkyō Kokusai Kūkō），是位於日本千葉縣成田市的國際機場，與羽田機場並列為東京兩大聯外機場。占地1,111公頃，擁有3座客運航廈，客運流量居日本第二位，貨運吞吐量則居日本第一、全球第九。根據日本機場分類法，其劃分為據點機場。"],"id":["1"],"title":["成田国际机场"]}
```

## Dependency pairs with UniDic

The token filter `japanese_dependency` has models for IPADIC and for the three UniDic. [Search with Dependency Pairs](dependency_pairs.md#with-unidic) runs its example with UniDic.
