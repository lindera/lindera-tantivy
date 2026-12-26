//! Search with dependency pairs: five ways to query the same index, three with
//! the words of the query and two with the dependency pairs that the token
//! filters `japanese_dependency` and `japanese_dependency_pair` make.
//!
//! A Tantivy token holds only the text, the offsets and the position, so the
//! dependencies themselves cannot reach an index. `japanese_dependency_pair`
//! replaces the tokens of a text with one token for each bunsetsu that depends
//! on another, a pair of words such as `頭痛>治す`, so `LinderaTokenizer` with
//! the two filters is the tokenizer of a field of pairs. A document has its text
//! as it is in three fields:
//!
//! - `text`, with the content words of the text in their base forms;
//! - `pairs_a`, with the pairs A of `PairForm::Word` (`form: word`), such as
//!   `頭痛>治す`;
//! - `pairs_b`, with the pairs B of `PairForm::WordParticle`
//!   (`form: word_particle`), such as `頭痛/を>治す`.
//!
//! The words and the pairs of a query are the tokens that
//! `Index::tokenizer_for_field` gives for it. The five ways:
//!
//! - OR: a `BooleanQuery` of a `TermQuery` for each word, with `Occur::Should`.
//! - AND: the same with `Occur::Must`.
//! - The phrase: `QueryParser` with the query in double quotes, which gives a
//!   `PhraseQuery` of the words at their positions in the query. The filters of
//!   the field `text` drop tokens and leave their positions empty, so the phrase
//!   finds the words in the order of the query and at its distances: 犬が人を噛んだ
//!   has 犬, 人 and 噛む at 0, 2 and 4.
//! - OR + pairs: OR, with a constant added to the score of a document for each
//!   pair of the query that it has.
//! - OR, a pair B: OR, only the documents that have a pair B of the query, by the
//!   score of their words.
//!
//! Each pair of a query is taken once: a text that has a pair twice gives it
//! twice, and a document would get the boost of the pair twice. Each pair is a
//! `TermQuery`. `QueryParser` does not fit a field of pairs: it makes a phrase of
//! a text that gives two pairs or more.
//!
//! `japanese_dependency_pair` reads what `japanese_dependency` wrote on the
//! tokens, and returns an error for a text that has a token when
//! `japanese_dependency` is not before it. A Tantivy tokenizer cannot return an
//! error, so `LinderaTokenizer` panics on it. In an index, `add_document` returns
//! `Ok`, the thread that indexes the document panics, and `commit` returns only
//! "An error occurred in a thread": the message of the filter is in the output
//! of the panic only.
//!
//! The page "Search with Dependency Pairs" of the documentation
//! (<https://lindera.github.io/lindera-tantivy/guide/dependency_pairs.html>)
//! shows the output and how to read it. The first argument chooses the dictionary, `ipadic` (the
//! default) or `unidic`, and the build has to embed it and its model. Run it
//! with IPADIC:
//!
//! ```shell
//! cargo run --example dependency_pairs --features embed-ipadic,embed-dependency-ipadic
//! ```
//!
//! or with UniDic:
//!
//! ```shell
//! cargo run --example dependency_pairs --features embed-unidic,embed-dependency-unidic -- unidic
//! ```

#[cfg(feature = "dependency")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    example::run()
}

#[cfg(not(feature = "dependency"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Ok(())
}

#[cfg(feature = "dependency")]
mod example {
    use std::collections::{BTreeMap, BTreeSet};
    use std::error::Error;

    use lindera::LinderaResult;
    use lindera::analysis::token_filter::japanese_base_form::JapaneseBaseFormTokenFilter;
    use lindera::analysis::token_filter::japanese_dependency::JapaneseDependencyTokenFilter;
    use lindera::analysis::token_filter::japanese_dependency_pair::{
        JapaneseDependencyPairTokenFilter, PairForm,
    };
    use lindera::analysis::token_filter::{BoxTokenFilter, TokenFilter};
    use lindera::dictionary::load_dictionary;
    use lindera::mode::Mode;
    use lindera::segmenter::Segmenter;
    use lindera::token::Token;
    use lindera_tantivy::tokenizer::LinderaTokenizer;
    use tantivy::collector::TopDocs;
    use tantivy::query::{BooleanQuery, ConstScoreQuery, Occur, Query, QueryParser, TermQuery};
    use tantivy::schema::{
        Field, IndexRecordOption, STORED, STRING, Schema, TextFieldIndexing, TextOptions, Value,
    };
    use tantivy::tokenizer::TokenStream;
    use tantivy::{Index, Searcher, TantivyDocument, Term, doc};

    /// The documents: a group for each query, A for Q1, B for Q2 and C for Q3.
    ///
    /// Each group has the text of its query, the same meaning in other words,
    /// and the words of the query in other relations, or some of them, so that
    /// the ways to query find different documents. The example of lindera-sqlite
    /// has the same documents and queries.
    const DOCUMENTS: [(&str, &str); 20] = [
        // The same sentence, the same in another word order, the roles reversed,
        // a relative clause, the passive, every word in another event, no 犬, and
        // 犬 alone.
        ("A1", "犬が人を噛んだ。"),
        ("A2", "人を犬が噛んだ。"),
        ("A3", "人が犬を噛んだ。"),
        ("A4", "犬が噛んだ人が病院に運ばれた。"),
        ("A5", "人が犬に噛まれた。"),
        ("A6", "犬と遊んだ人が猫に噛まれた。"),
        ("A7", "猫が人を噛んだ。"),
        ("A8", "犬が吠えた。"),
        // The same phrase, the same in another word order, every word with 近い
        // on another word, 近く in place of 近い, no ホテル, and ホテル alone.
        ("B1", "駅に近いホテルに泊まった。"),
        ("B2", "そのホテルは駅に近い。"),
        ("B3", "駅から遠いが海に近いホテルだ。"),
        ("B4", "駅の近くのホテルを探した。"),
        ("B5", "駅に近い公園で遊んだ。"),
        ("B6", "ホテルの朝食がおいしい。"),
        // The same phrase, the same in another word order, a means, the negation,
        // every word in another relation, and 効く in place of 治す.
        ("C1", "頭痛を治す薬を買った。"),
        ("C2", "この薬は頭痛を治す。"),
        ("C3", "薬で頭痛を治した。"),
        ("C4", "頭痛は治さずに放置した。薬は嫌いだ。"),
        ("C5", "この薬を飲むと頭痛になることがある。"),
        ("C6", "頭痛に効く薬を探した。"),
    ];

    /// The queries, as a user would type them, and what each looks for.
    const QUERIES: [(&str, &str, &str); 3] = [
        (
            "Q1",
            "犬が人を噛んだ",
            "a dog bites a person (the dog is the subject)",
        ),
        ("Q2", "駅に近いホテル", "a hotel that is near the station"),
        ("Q3", "頭痛を治す薬", "a medicine that cures a headache"),
    ];

    /// The boost for each pair A of the query that a document has.
    ///
    /// The weights of the pairs are those with the best nDCG@10 on the split dev
    /// of JQaRA, among 0, 0.25, 0.5, 1, 2 and 4 for each: the program in `eval/`
    /// measures them, and the page "Measuring the Weights" of the documentation
    /// gives the results.
    const WEIGHT_A: f32 = 0.25;

    /// The boost for each pair B of the query that a document has. B names the
    /// particle, which tells the subject from the object, so it weighs more.
    const WEIGHT_B: f32 = 0.5;

    /// A dictionary that the example runs with.
    struct Dictionary {
        /// Its name, as in `embedded://<name>` and in the features
        /// `embed-<name>` and `embed-dependency-<name>`.
        name: &'static str,
        /// The first levels of `part_of_speech` of its content words, which
        /// the field text keeps.
        content_words: &'static [&'static str],
    }

    /// The dictionaries, the first being the default.
    ///
    /// The content words are the nouns, the verbs and the adjectives. UniDic
    /// gives a first level of their own to some words that IPADIC tags under
    /// these: 代名詞 (名詞,代名詞 in IPADIC), 形状詞 (名詞,形容動詞語幹) and
    /// 接尾辞 (名詞,接尾, 形容詞,接尾 and 動詞,接尾), such as 薬 in 市販薬.
    /// With these, the field text has the same words with both dictionaries.
    const DICTIONARIES: [Dictionary; 2] = [
        Dictionary {
            name: "ipadic",
            content_words: &["名詞", "動詞", "形容詞"],
        },
        Dictionary {
            name: "unidic",
            content_words: &["名詞", "代名詞", "形状詞", "動詞", "形容詞", "接尾辞"],
        },
    ];

    /// A token filter that keeps the content words, the tokens whose
    /// `part_of_speech` is one of the parts of speech it holds.
    ///
    /// `japanese_keep_tags` compares the whole tag of up to four levels, such as
    /// 名詞,一般,*,*, so it would need every tag of these to be listed.
    #[derive(Clone)]
    struct ContentWords(&'static [&'static str]);

    impl TokenFilter for ContentWords {
        fn name(&self) -> &'static str {
            "content_words"
        }

        fn apply(&self, tokens: &mut Vec<Token<'_>>) -> LinderaResult<()> {
            tokens.retain_mut(|token| {
                token
                    .get("part_of_speech")
                    .is_some_and(|part_of_speech| self.0.contains(&part_of_speech))
            });
            Ok(())
        }
    }

    /// Builds the tokenizer of a field of pairs of the form `form`:
    /// `LinderaTokenizer` with the token filter `japanese_dependency`, with the
    /// model that the feature `embed-dependency-<dictionary>` embeds, and the
    /// token filter `japanese_dependency_pair` after it.
    fn pair_tokenizer(dictionary: &str, form: PairForm) -> LinderaResult<LinderaTokenizer> {
        let mut tokenizer = LinderaTokenizer::from_segmenter(Segmenter::new(
            Mode::Normal,
            load_dictionary(&format!("embedded://{dictionary}"))?,
            None,
        ));
        tokenizer.append_token_filter(BoxTokenFilter::from(
            JapaneseDependencyTokenFilter::from_embedded(dictionary)?,
        ));
        tokenizer.append_token_filter(BoxTokenFilter::from(
            JapaneseDependencyPairTokenFilter::new(form),
        ));
        Ok(tokenizer)
    }

    /// The texts and the positions of the tokens that the tokenizer of `field`
    /// gives for `text`, as the index gets them.
    fn tokens(index: &Index, field: Field, text: &str) -> tantivy::Result<Vec<(String, usize)>> {
        let mut tokenizer = index.tokenizer_for_field(field)?;
        let mut token_stream = tokenizer.token_stream(text);
        let mut tokens = Vec::new();
        while token_stream.advance() {
            let token = token_stream.token();
            tokens.push((token.text.clone(), token.position));
        }
        Ok(tokens)
    }

    /// The fields of the index.
    #[derive(Clone, Copy)]
    struct Fields {
        id: Field,
        text: Field,
        pairs_a: Field,
        pairs_b: Field,
    }

    /// The pairs of a text, each once.
    struct Pairs {
        /// The pairs A, from the field `pairs_a`.
        a: BTreeSet<String>,
        /// The pairs B, from the field `pairs_b`.
        b: BTreeSet<String>,
    }

    impl Pairs {
        /// The pairs of `text`, from the tokenizers of the fields `pairs_a` and
        /// `pairs_b`.
        fn of(index: &Index, fields: Fields, text: &str) -> tantivy::Result<Self> {
            let set = |field| -> tantivy::Result<BTreeSet<String>> {
                Ok(tokens(index, field, text)?
                    .into_iter()
                    .map(|(pair, _)| pair)
                    .collect())
            };
            Ok(Self {
                a: set(fields.pairs_a)?,
                b: set(fields.pairs_b)?,
            })
        }

        /// The pairs of `self` that `other` has too, A first.
        fn shared<'a>(&'a self, other: &'a Pairs) -> impl Iterator<Item = &'a String> {
            self.a
                .intersection(&other.a)
                .chain(self.b.intersection(&other.b))
        }
    }

    /// Joins the words or the pairs with spaces, for the output.
    fn joined<'a>(items: impl IntoIterator<Item = &'a String>) -> String {
        items
            .into_iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// A query, analyzed by the tokenizers of the fields.
    struct Analyzed<'a> {
        /// The text of the query, as typed.
        text: &'a str,
        /// Its words and their positions, from the field `text`.
        words: Vec<(String, usize)>,
        /// Its pairs.
        pairs: Pairs,
    }

    /// A way to query the documents. Each scores a document by BM25 of its
    /// words, but [`Way::WithPairs`], and the documents of the same score are in
    /// the order they were added.
    #[derive(Clone, Copy)]
    enum Way {
        /// The documents with any of the words of the query.
        Any,
        /// The documents with all of them.
        All,
        /// The documents with them in the order of the query, at its distances.
        Phrase,
        /// The documents of [`Way::Any`], with [`WEIGHT_A`] added to the score
        /// for each pair A of the query that a document has, and [`WEIGHT_B`]
        /// for each pair B.
        WithPairs,
        /// The documents of [`Way::Any`] that have a pair B of the query.
        WithPairB,
    }

    /// The ways, in the order of the output.
    const WAYS: [Way; 5] = [
        Way::Any,
        Way::All,
        Way::Phrase,
        Way::WithPairs,
        Way::WithPairB,
    ];

    impl Way {
        /// The heading of the way in the output: its name and what it is for.
        /// That of [`Way::WithPairB`] names the pairs B of `query`.
        fn label(self, query: &Analyzed) -> String {
            match self {
                Way::Any => "OR: every document on the subject".to_string(),
                Way::All => "AND: every word, in any relation".to_string(),
                Way::Phrase => "phrase: the text of the query itself".to_string(),
                Way::WithPairs => format!(
                    "OR + pairs: the same relations first; +{WEIGHT_A} a pair A, +{WEIGHT_B} a pair B"
                ),
                Way::WithPairB => {
                    let pairs: Vec<&str> = query.pairs.b.iter().map(String::as_str).collect();
                    format!(
                        "OR, a pair B: only the documents where a word has the role of the query ({})",
                        pairs.join(", ")
                    )
                }
            }
        }

        /// The query of the way, as the output shows it, for the ways with the
        /// words alone.
        fn shown(self, query: &Analyzed) -> Option<String> {
            let words = |occur: &str| {
                let clauses: Vec<String> = query
                    .words
                    .iter()
                    .map(|(word, _)| format!("{occur} {word}"))
                    .collect();
                format!("BooleanQuery({})", clauses.join(", "))
            };
            match self {
                Way::Any => Some(words("Should")),
                Way::All => Some(words("Must")),
                Way::Phrase => {
                    let terms: Vec<String> = query
                        .words
                        .iter()
                        .map(|(word, position)| format!("{word}@{position}"))
                        .collect();
                    Some(format!("PhraseQuery({})", terms.join(" ")))
                }
                Way::WithPairs | Way::WithPairB => None,
            }
        }

        /// Whether the way uses the pairs, whose matches the output shows.
        fn uses_pairs(self) -> bool {
            matches!(self, Way::WithPairs | Way::WithPairB)
        }

        /// The Tantivy query of the way for `query`.
        fn query(
            self,
            index: &Index,
            fields: Fields,
            query: &Analyzed,
        ) -> Result<Box<dyn Query>, Box<dyn Error>> {
            // The term `text` of `field`.
            let term = |field, text: &str, option| -> Box<dyn Query> {
                Box::new(TermQuery::new(Term::from_field_text(field, text), option))
            };
            // The words of the query, each a clause with `occur`.
            let words = |occur| {
                BooleanQuery::new(
                    query
                        .words
                        .iter()
                        .map(|(word, _)| {
                            (occur, term(fields.text, word, IndexRecordOption::WithFreqs))
                        })
                        .collect(),
                )
            };
            // The pairs of `pairs` in `field`, each adding `weight` when a
            // document has it.
            let boosts = |field, pairs: &BTreeSet<String>, weight| {
                pairs
                    .iter()
                    .map(|pair| -> (Occur, Box<dyn Query>) {
                        let pair = term(field, pair, IndexRecordOption::Basic);
                        (Occur::Should, Box::new(ConstScoreQuery::new(pair, weight)))
                    })
                    .collect::<Vec<_>>()
            };
            Ok(match self {
                Way::Any => Box::new(words(Occur::Should)),
                Way::All => Box::new(words(Occur::Must)),
                Way::Phrase => QueryParser::for_index(index, vec![fields.text])
                    .parse_query(&format!("\"{}\"", query.text))?,
                Way::WithPairs => {
                    let mut clauses: Vec<(Occur, Box<dyn Query>)> =
                        vec![(Occur::Must, Box::new(words(Occur::Should)))];
                    clauses.extend(boosts(fields.pairs_a, &query.pairs.a, WEIGHT_A));
                    clauses.extend(boosts(fields.pairs_b, &query.pairs.b, WEIGHT_B));
                    Box::new(BooleanQuery::new(clauses))
                }
                Way::WithPairB => {
                    // A document must have a pair B of the query, which adds
                    // nothing to its score.
                    let pair_b = BooleanQuery::new(
                        query
                            .pairs
                            .b
                            .iter()
                            .map(|pair| {
                                (
                                    Occur::Should,
                                    term(fields.pairs_b, pair, IndexRecordOption::Basic),
                                )
                            })
                            .collect(),
                    );
                    Box::new(BooleanQuery::new(vec![
                        (Occur::Must, Box::new(words(Occur::Should))),
                        (
                            Occur::Must,
                            Box::new(ConstScoreQuery::new(Box::new(pair_b), 0.0)),
                        ),
                    ]))
                }
            })
        }
    }

    /// The names and the scores of the documents that `query` finds, best
    /// first.
    fn rank(
        searcher: &Searcher,
        query: &dyn Query,
        id: Field,
    ) -> tantivy::Result<Vec<(String, f32)>> {
        let top_docs = searcher.search(
            query,
            &TopDocs::with_limit(DOCUMENTS.len()).order_by_score(),
        )?;
        let mut ranking = Vec::new();
        for (score, address) in top_docs {
            let document: TantivyDocument = searcher.doc(address)?;
            let name = document
                .get_first(id)
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_string();
            ranking.push((name, score));
        }
        Ok(ranking)
    }

    pub fn run() -> Result<(), Box<dyn Error>> {
        // The dictionary that the first argument names, IPADIC without one.
        let name = std::env::args()
            .nth(1)
            .unwrap_or_else(|| DICTIONARIES[0].name.to_string());
        let dictionary = DICTIONARIES
            .iter()
            .find(|dictionary| dictionary.name == name)
            .ok_or_else(|| {
                let names: Vec<_> = DICTIONARIES
                    .iter()
                    .map(|dictionary| dictionary.name)
                    .collect();
                format!(
                    "unknown dictionary {name}: choose one of {}",
                    names.join(", ")
                )
            })?;
        let with_features = |error: lindera::error::LinderaError| {
            format!(
                "{error} (build the example with the features embed-{0} and embed-dependency-{0})",
                dictionary.name
            )
        };

        // The field text has the content words in their base forms, with their
        // positions for the phrase; the fields pairs_a and pairs_b have the
        // pairs A and B of the same text.
        let pairs_options = |tokenizer: &str| {
            TextOptions::default().set_indexing_options(
                TextFieldIndexing::default()
                    .set_tokenizer(tokenizer)
                    .set_index_option(IndexRecordOption::Basic),
            )
        };
        let mut schema_builder = Schema::builder();
        let fields = Fields {
            id: schema_builder.add_text_field("id", STRING | STORED),
            text: schema_builder.add_text_field(
                "text",
                TextOptions::default()
                    .set_indexing_options(
                        TextFieldIndexing::default()
                            .set_tokenizer("lang_ja")
                            .set_index_option(IndexRecordOption::WithFreqsAndPositions),
                    )
                    .set_stored(),
            ),
            pairs_a: schema_builder.add_text_field("pairs_a", pairs_options("pairs_a")),
            pairs_b: schema_builder.add_text_field("pairs_b", pairs_options("pairs_b")),
        };
        let index = Index::create_in_ram(schema_builder.build());

        let mut tokenizer = LinderaTokenizer::from_segmenter(Segmenter::new(
            Mode::Normal,
            load_dictionary(&format!("embedded://{}", dictionary.name)).map_err(with_features)?,
            None,
        ));
        tokenizer.append_token_filter(BoxTokenFilter::from(JapaneseBaseFormTokenFilter::new()));
        tokenizer.append_token_filter(BoxTokenFilter::from(ContentWords(dictionary.content_words)));
        index.tokenizers().register("lang_ja", tokenizer);
        index.tokenizers().register(
            "pairs_a",
            pair_tokenizer(dictionary.name, PairForm::Word).map_err(with_features)?,
        );
        index.tokenizers().register(
            "pairs_b",
            pair_tokenizer(dictionary.name, PairForm::WordParticle).map_err(with_features)?,
        );

        println!("## Documents");
        let mut documents = BTreeMap::new();
        // One thread writes the index, so that the documents of the same score
        // are in the order they were added. With several threads, the segment
        // that a document goes to, and with it that order, changes from run to
        // run.
        let mut index_writer = index.writer_with_num_threads(1, 50_000_000)?;
        for (name, body) in DOCUMENTS {
            let pairs = Pairs::of(&index, fields, body)?;
            println!("{name} {body}");
            println!("   A: {}", joined(&pairs.a));
            println!("   B: {}", joined(&pairs.b));
            index_writer.add_document(doc!(
                fields.id => name,
                fields.text => body,
                fields.pairs_a => body,
                fields.pairs_b => body,
            ))?;
            documents.insert(name, (body, pairs));
        }
        index_writer.commit()?;

        let reader = index.reader()?;
        let searcher = reader.searcher();

        println!();
        println!("## Queries");
        for (name, text, intent) in QUERIES {
            let query = Analyzed {
                text,
                words: tokens(&index, fields.text, text)?,
                pairs: Pairs::of(&index, fields, text)?,
            };
            println!("{name} {text}");
            println!("   intent: {intent}");
            println!(
                "   words: {}",
                joined(query.words.iter().map(|(word, _)| word))
            );
            println!("   A: {}", joined(&query.pairs.a));
            println!("   B: {}", joined(&query.pairs.b));

            for way in WAYS {
                match way.shown(&query) {
                    Some(shown) => println!("   [{}] {shown}", way.label(&query)),
                    None => println!("   [{}]", way.label(&query)),
                }
                let ranking = rank(
                    &searcher,
                    way.query(&index, fields, &query)?.as_ref(),
                    fields.id,
                )?;
                if ranking.is_empty() {
                    println!("      (no document)");
                }
                for (place, (document, score)) in ranking.iter().enumerate() {
                    let (body, pairs) = &documents[document.as_str()];
                    let matched = joined(query.pairs.shared(pairs));
                    let line = if way.uses_pairs() && !matched.is_empty() {
                        format!("{document} {body}  ({matched})")
                    } else {
                        format!("{document} {body}")
                    };
                    println!("      {}. {score:5.2}  {line}", place + 1);
                }
            }
        }
        Ok(())
    }
}
