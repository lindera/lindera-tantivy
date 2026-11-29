//! Search with dependency pairs: the dependencies that the token filter
//! `japanese_dependency` finds, indexed as terms of a field of their own, boost
//! the documents of a query.
//!
//! A Tantivy token holds only the text, the offsets and the position, so the
//! dependencies cannot reach an index through `LinderaTokenizer`. This example
//! calls Lindera itself to make pairs of words from the dependencies, puts them
//! in a second field, and adds a constant to the score of a document for each
//! pair of the query that the document has.
//!
//! The section "Search with dependency pairs" of the README shows the output and
//! how to read it. Run it with:
//!
//! ```shell
//! cargo run --example dependency_pairs --features embed-ipadic,embed-dependency-ipadic
//! ```

#[cfg(all(feature = "embed-ipadic", feature = "embed-dependency-ipadic"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    example::run()
}

#[cfg(not(all(feature = "embed-ipadic", feature = "embed-dependency-ipadic")))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Ok(())
}

#[cfg(all(feature = "embed-ipadic", feature = "embed-dependency-ipadic"))]
mod example {
    use std::collections::{BTreeMap, BTreeSet};
    use std::error::Error;

    use lindera::LinderaResult;
    use lindera::analysis::token_filter::japanese_base_form::JapaneseBaseFormTokenFilter;
    use lindera::analysis::token_filter::japanese_dependency::JapaneseDependencyTokenFilter;
    use lindera::analysis::token_filter::{BoxTokenFilter, TokenFilter};
    use lindera::analysis::tokenizer::Tokenizer;
    use lindera::dictionary::load_dictionary;
    use lindera::mode::Mode;
    use lindera::segmenter::Segmenter;
    use lindera::token::{BunsetsuRole, Token};
    use lindera_tantivy::tokenizer::LinderaTokenizer;
    use tantivy::collector::TopDocs;
    use tantivy::query::{BooleanQuery, ConstScoreQuery, Occur, Query, TermQuery};
    use tantivy::schema::{
        Field, IndexRecordOption, STORED, STRING, Schema, TextFieldIndexing, TextOptions, Value,
    };
    use tantivy::tokenizer::TokenStream;
    use tantivy::{Index, Searcher, TantivyDocument, Term, doc};

    /// The documents: four on dogs that bite, three on cheap hotels near a
    /// station, and four on a medicine for a headache.
    const DOCUMENTS: [(&str, &str); 11] = [
        ("A1", "散歩中の犬が通行人を噛んだ。"),
        ("A2", "男が警察犬を噛んで逮捕された。"),
        ("A3", "人が犬を噛むとニュースになる。"),
        ("A4", "犬に噛まれた人が病院に運ばれた。"),
        ("B1", "安いホテルが駅の近くに多い。"),
        ("B2", "駅の近くの安い居酒屋とホテルを紹介する。"),
        ("B3", "ホテルは高いが、朝食は安い。"),
        ("C1", "この薬は頭痛を治す効果がある。"),
        ("C2", "頭痛を素早く治す市販薬の選び方を解説する。"),
        ("C3", "この薬を飲むと頭痛になることがある。"),
        ("C4", "頭痛は治さずに放置した。薬は嫌いだ。"),
    ];

    /// The queries, as a user would type them, without 。 (see [`end_sentence`]).
    const QUERIES: [(&str, &str); 3] = [
        ("Q1", "犬が人を噛んだ事件"),
        ("Q2", "駅に近い安いホテル"),
        ("Q3", "頭痛を治す薬"),
    ];

    /// The boost for each pair A of the query that a document has.
    const WEIGHT_A: f32 = 1.0;

    /// The boost for each pair B of the query that a document has. B names the
    /// particle, which tells the subject from the object, so it weighs more.
    const WEIGHT_B: f32 = 2.0;

    /// A token filter that keeps the nouns, the verbs and the adjectives, the
    /// words of IPADIC whose `part_of_speech` is 名詞, 動詞 or 形容詞.
    ///
    /// `japanese_keep_tags` compares the whole tag of up to four levels, such as
    /// 名詞,一般,*,*, so it would need every tag of the three to be listed.
    #[derive(Clone)]
    struct ContentWords;

    impl TokenFilter for ContentWords {
        fn name(&self) -> &'static str {
            "content_words"
        }

        fn apply(&self, tokens: &mut Vec<Token<'_>>) -> LinderaResult<()> {
            tokens.retain_mut(|token| {
                matches!(
                    token.get("part_of_speech"),
                    Some("名詞") | Some("動詞") | Some("形容詞")
                )
            });
            Ok(())
        }
    }

    /// A bunsetsu of a text.
    struct Bunsetsu {
        /// The surfaces of its tokens.
        text: String,
        /// The number of the bunsetsu it depends on, in the same sentence.
        head: Option<u32>,
        /// The base form of its head word.
        word: Option<String>,
        /// Its function word, when that is a particle.
        particle: Option<String>,
    }

    /// The dependency pairs of a text.
    struct Pairs {
        /// `<word>><head word>`, such as `頭痛>治す`.
        a: BTreeSet<String>,
        /// `<word>/<particle>><head word>`, such as `頭痛/を>治す`.
        b: BTreeSet<String>,
        /// Each bunsetsu and the one it depends on, as `頭痛を→治す`, for the output.
        arcs: Vec<String>,
    }

    impl Pairs {
        /// The pairs A and B, as the terms of the field `pairs`.
        fn terms(&self) -> impl Iterator<Item = &String> {
            self.a.iter().chain(self.b.iter())
        }
    }

    /// Makes the dependency pairs of `text` with `analyzer`, a tokenizer that
    /// has the token filter `japanese_dependency`.
    ///
    /// The tokens are grouped into bunsetsu by `Token::dependency()`. The word of
    /// a bunsetsu is the base form of its head word, and its particle the surface
    /// of its function word when that is a particle (助詞). Each bunsetsu that
    /// depends on another gives a pair A of its word and the word of its head,
    /// and a pair B with its particle too, when it has one.
    fn pairs(analyzer: &Tokenizer, text: &str) -> Result<Pairs, Box<dyn Error>> {
        let mut tokens = analyzer.tokenize(text)?;
        let mut bunsetsu: BTreeMap<(u32, u32), Bunsetsu> = BTreeMap::new();
        for token in tokens.iter_mut() {
            let dependency = token
                .dependency()
                .ok_or("japanese_dependency did not analyze the text")?
                .clone();
            let surface = token.surface.to_string();
            let part_of_speech = token.get("part_of_speech").unwrap_or_default().to_string();
            let base_form = match token.get("base_form") {
                Some(form) if form != "*" && !form.is_empty() => form.to_string(),
                _ => surface.clone(),
            };
            let entry = bunsetsu
                .entry((dependency.sentence, dependency.bunsetsu))
                .or_insert_with(|| Bunsetsu {
                    text: String::new(),
                    head: dependency.head,
                    word: None,
                    particle: None,
                });
            entry.text.push_str(&surface);
            match dependency.role {
                BunsetsuRole::Head | BunsetsuRole::HeadAndFunction => entry.word = Some(base_form),
                BunsetsuRole::Function if part_of_speech == "助詞" => {
                    entry.particle = Some(surface)
                }
                _ => {}
            }
        }

        let mut pairs = Pairs {
            a: BTreeSet::new(),
            b: BTreeSet::new(),
            arcs: Vec::new(),
        };
        for (&(sentence, _), dependent) in &bunsetsu {
            let head = dependent
                .head
                .and_then(|number| bunsetsu.get(&(sentence, number)));
            pairs.arcs.push(format!(
                "{}→{}",
                dependent.text,
                head.map_or("(root)", |head| head.text.as_str())
            ));
            if let (Some(head), Some(word)) = (head, &dependent.word)
                && let Some(head_word) = &head.word
            {
                pairs.a.insert(format!("{word}>{head_word}"));
                if let Some(particle) = &dependent.particle {
                    pairs.b.insert(format!("{word}/{particle}>{head_word}"));
                }
            }
        }
        Ok(pairs)
    }

    /// Adds 。 to a query that does not end with it.
    ///
    /// The chunker of Lindera 7.1.0 joins a noun at the end of a text to the
    /// bunsetsu before it (lindera/lindera#1499): 犬が人を噛んだ事件 has the
    /// bunsetsu 噛んだ事件 and no pair with 噛む, while 犬が人を噛んだ事件。 has
    /// 噛んだ and 事件。. Queries often end with a noun.
    fn end_sentence(query: &str) -> String {
        if query.ends_with('。') {
            query.to_string()
        } else {
            format!("{query}。")
        }
    }

    /// Joins the pairs of a set with spaces, for the output.
    fn joined<'a>(pairs: impl IntoIterator<Item = &'a String>) -> String {
        pairs
            .into_iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The names and the scores of the documents that `query` finds, best first.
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
        // The tokenizer of Lindera that analyzes the dependencies, with the model
        // for IPADIC that the feature embed-dependency-ipadic embeds.
        let mut analyzer = Tokenizer::new(Segmenter::new(
            Mode::Normal,
            load_dictionary("embedded://ipadic")?,
            None,
        ));
        analyzer.append_token_filter(BoxTokenFilter::from(
            JapaneseDependencyTokenFilter::from_embedded("ipadic")?,
        ));

        // The field text has the content words in their base forms; the field
        // pairs has the pairs, which the whitespace tokenizer keeps whole.
        let mut schema_builder = Schema::builder();
        let id = schema_builder.add_text_field("id", STRING | STORED);
        let text = schema_builder.add_text_field(
            "text",
            TextOptions::default()
                .set_indexing_options(
                    TextFieldIndexing::default()
                        .set_tokenizer("lang_ja")
                        .set_index_option(IndexRecordOption::WithFreqsAndPositions),
                )
                .set_stored(),
        );
        let pairs_field = schema_builder.add_text_field(
            "pairs",
            TextOptions::default()
                .set_indexing_options(
                    TextFieldIndexing::default()
                        .set_tokenizer("whitespace")
                        .set_index_option(IndexRecordOption::Basic),
                )
                .set_stored(),
        );
        let index = Index::create_in_ram(schema_builder.build());

        let mut tokenizer = LinderaTokenizer::from_segmenter(Segmenter::new(
            Mode::Normal,
            load_dictionary("embedded://ipadic")?,
            None,
        ));
        tokenizer.append_token_filter(BoxTokenFilter::from(JapaneseBaseFormTokenFilter::new()));
        tokenizer.append_token_filter(BoxTokenFilter::from(ContentWords));
        index.tokenizers().register("lang_ja", tokenizer);

        println!("## Documents");
        let mut document_pairs = BTreeMap::new();
        let mut index_writer = index.writer(50_000_000)?;
        for (name, body) in DOCUMENTS {
            let pairs = pairs(&analyzer, body)?;
            println!("{name} {body}");
            println!("   bunsetsu: {}", pairs.arcs.join("  "));
            println!("   A: {}", joined(&pairs.a));
            println!("   B: {}", joined(&pairs.b));
            index_writer.add_document(doc!(
                id => name,
                text => body,
                pairs_field => joined(pairs.terms()),
            ))?;
            document_pairs.insert(name, pairs);
        }
        index_writer.commit()?;

        let reader = index.reader()?;
        let searcher = reader.searcher();
        let mut query_tokenizer = index.tokenizer_for_field(text)?;

        println!();
        println!("## Queries");
        for (name, typed) in QUERIES {
            let query_text = end_sentence(typed);
            let pairs = pairs(&analyzer, &query_text)?;
            let mut words = Vec::new();
            let mut token_stream = query_tokenizer.token_stream(&query_text);
            while token_stream.advance() {
                words.push(token_stream.token().text.clone());
            }
            println!("{name} {query_text}");
            println!("   bunsetsu: {}", pairs.arcs.join("  "));
            println!("   words: {}", words.join(" "));
            println!("   A: {}", joined(&pairs.a));
            println!("   B: {}", joined(&pairs.b));

            // By the words: BM25 over the field text, each word on its own.
            let by_words = BooleanQuery::new(
                words
                    .iter()
                    .map(|word| -> (Occur, Box<dyn Query>) {
                        (
                            Occur::Should,
                            Box::new(TermQuery::new(
                                Term::from_field_text(text, word),
                                IndexRecordOption::WithFreqs,
                            )),
                        )
                    })
                    .collect(),
            );

            // With the pairs: the documents of the words, each with a constant
            // added for each pair of the query that it has. The pairs reorder
            // the documents and add none.
            let mut clauses: Vec<(Occur, Box<dyn Query>)> =
                vec![(Occur::Must, Box::new(by_words.clone()))];
            for (terms, weight) in [(&pairs.a, WEIGHT_A), (&pairs.b, WEIGHT_B)] {
                for term in terms {
                    clauses.push((
                        Occur::Should,
                        Box::new(ConstScoreQuery::new(
                            Box::new(TermQuery::new(
                                Term::from_field_text(pairs_field, term),
                                IndexRecordOption::Basic,
                            )),
                            weight,
                        )),
                    ));
                }
            }
            let with_pairs = BooleanQuery::new(clauses);

            let left = rank(&searcher, &by_words, id)?;
            let right = rank(&searcher, &with_pairs, id)?;
            println!("   by the words    with the pairs");
            for (rank, ((left_name, left_score), (right_name, right_score))) in
                left.iter().zip(right.iter()).enumerate()
            {
                let matched = document_pairs
                    .get(right_name.as_str())
                    .map(|document| {
                        joined(
                            pairs
                                .terms()
                                .filter(|term| document.terms().any(|other| other == *term)),
                        )
                    })
                    .unwrap_or_default();
                let line = format!(
                    "   {}. {left_name} {left_score:5.2}    {}. {right_name} {right_score:5.2}  {matched}",
                    rank + 1,
                    rank + 1
                );
                println!("{}", line.trim_end());
            }
        }
        Ok(())
    }
}
