//! The tests of the index, of the search and of the server. They need no embedding model: a
//! fake one stands in.
//!
//! They need a dictionary and a model of the dependency filter, and download nothing. With the
//! feature `embedded`, they take those that are built in:
//!
//! ```shell
//! cargo test --manifest-path examples/wikinews/Cargo.toml --features embedded
//! ```
//!
//! Without the feature, they read those that the program `index` downloaded into
//! `examples/wikinews/data/`; when they are not there, each test here says that it is skipped,
//! and passes.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::thread;

use lindera_tantivy_wikinews::embedder::Embedder;
use lindera_tantivy_wikinews::server::{Application, make_server, serve};
use lindera_tantivy_wikinews::{
    Article, Builder, EMBEDDED, Entry, Meta, Mode, QueryPairs, Result, SearchResult, Store,
    WEIGHT_PAIR, WEIGHT_PARTICLE, document_text, resources,
};
use serde_json::{Value, json};

/// The articles of the tests.
fn articles() -> Vec<Article> {
    let article = |id, title: &str, text: &str, categories: &[&str], created: &str| Article {
        id,
        title: title.to_string(),
        text: text.to_string(),
        categories: categories
            .iter()
            .map(|category| category.to_string())
            .collect(),
        created: created.to_string(),
    };
    vec![
        article(
            11,
            "東北で地震",
            "東北地方で大きな地震が起きた。津波の心配はない。",
            &["日本", "気象"],
            "2024-01-01T00:00:00Z",
        ),
        article(
            12,
            "市長選挙",
            "市長を選ぶ選挙が行われ、新人が当選した。",
            &["政治"],
            "2024-02-01T00:00:00Z",
        ),
        article(
            13,
            "野球の決勝",
            "高校野球の決勝で投手が完封した。",
            &["スポーツ"],
            "2024-03-01T00:00:00Z",
        ),
        article(
            14,
            "避難の訓練",
            "学校で地震に備える訓練を行った。",
            &["社会"],
            "2024-04-01T00:00:00Z",
        ),
        // Two articles with the same words, in the two directions of the relation.
        article(15, "事件", "人が犬を噛んだ。", &[], "2024-05-01T00:00:00Z"),
        article(16, "事件", "犬が人を噛んだ。", &[], "2024-05-02T00:00:00Z"),
    ]
}

/// An embedder that counts three words in a text, so that texts on the same subject are near.
struct FakeEmbedder;

impl Embedder for FakeEmbedder {
    fn dimension(&self) -> usize {
        3
    }

    fn documents(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        texts.iter().map(|text| self.query(text)).collect()
    }

    fn query(&self, text: &str) -> Result<Vec<f32>> {
        let counts: Vec<f32> = ["地震", "選挙", "野球"]
            .iter()
            .map(|word| text.matches(word).count() as f32 + 0.01)
            .collect();
        let length = counts.iter().map(|count| count * count).sum::<f32>().sqrt();
        Ok(counts.iter().map(|count| count / length).collect())
    }
}

/// The directory of the example.
fn example() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The dictionary and the model of the dependency filter of the tests: those inside a build
/// with the feature `embedded`, or else the files that the program `index` downloaded, when
/// both are there.
fn sources() -> Option<(String, String)> {
    if cfg!(feature = "embedded") {
        return Some((EMBEDDED.to_string(), EMBEDDED.to_string()));
    }
    let (dictionary, model) =
        resources::resource_paths(lindera::get_version(), &example().join("data"));
    if dictionary.exists() && model.exists() {
        Some((
            dictionary.to_str()?.to_string(),
            model.to_str()?.to_string(),
        ))
    } else {
        None
    }
}

/// What the index of the tests is made with.
fn meta(dictionary: String, dependency_model: String) -> Meta {
    Meta {
        dump: "20240101".to_string(),
        model: "fake".to_string(),
        revision: String::new(),
        query_prefix: String::new(),
        document_prefix: String::new(),
        max_tokens: 0,
        dictionary,
        dependency_model,
        dimension: FakeEmbedder.dimension(),
    }
}

/// Makes the index of the tests in `directory`.
fn build(directory: &Path, dictionary: String, dependency_model: String) {
    let articles = articles();
    let texts: Vec<String> = articles.iter().map(document_text).collect();
    let mut builder = Builder::create(directory, meta(dictionary, dependency_model)).unwrap();
    builder
        .add(&articles, &FakeEmbedder.documents(&texts).unwrap())
        .unwrap();
    builder.finish().unwrap();
}

/// The index of the tests, made once, and the server that searches it.
struct Fixture {
    store: Store,
    /// The address of the server, such as `http://127.0.0.1:40123`.
    base: String,
}

/// The fixture, or `None` when the tests have no dictionary.
fn fixture() -> Option<&'static Fixture> {
    static FIXTURE: OnceLock<Option<Fixture>> = OnceLock::new();
    FIXTURE
        .get_or_init(|| {
            let (dictionary, dependency_model) = sources()?;
            // A value that lives as long as the tests is never dropped, so a temporary
            // directory here would stay behind. The index goes into the directory that cargo
            // gives to the tests, under `target/`, and replaces that of the last run.
            let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wikinews-index");
            if directory.exists() {
                std::fs::remove_dir_all(&directory).unwrap();
            }
            build(&directory, dictionary, dependency_model);

            // The server has an index of its own, opened from the same directory, and listens
            // on a free port of the loopback address. Its thread ends with the tests.
            let application = Application::new(
                Store::open(&directory).unwrap(),
                Box::new(FakeEmbedder),
                example().join("static").join("index.html"),
            );
            let server = make_server("127.0.0.1", 0).unwrap();
            let base = format!("http://{}", server.server_addr());
            thread::spawn(move || serve(&server, &application));

            Some(Fixture {
                store: Store::open(&directory).unwrap(),
                base,
            })
        })
        .as_ref()
}

/// The fixture of a test, or the end of the test when there is no dictionary.
macro_rules! fixture {
    () => {
        match fixture() {
            Some(fixture) => fixture,
            None => {
                eprintln!(
                    "skipped: no dictionary; build with --features embedded, or run the program index first"
                );
                return;
            }
        }
    };
}

/// Searches the index of the tests, with 10 results at most.
fn search(store: &Store, query: &str, mode: Mode, dependency: bool) -> SearchResult {
    store
        .search(&FakeEmbedder, query, mode, 10, dependency)
        .unwrap()
}

/// The ids of the results.
fn ids(result: &SearchResult) -> Vec<u64> {
    result.results.iter().map(|entry| entry.id).collect()
}

/// A snippet as pairs of a text and whether it matches.
fn snippet(entry: &Entry) -> Vec<(&str, bool)> {
    entry
        .snippet
        .iter()
        .map(|(text, matched)| (text.as_str(), *matched))
        .collect()
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

#[test]
fn the_index_has_a_document_and_an_embedding_for_each_article() {
    let store = &fixture!().store;
    assert_eq!(store.articles(), 6);
    assert_eq!(store.vectors().len(), 6);
    // 人>噛む and 犬>噛む at least, and others of the other articles.
    assert!(store.different_pairs().unwrap() >= 2);
    assert_eq!(store.meta().dump, "20240101");
}

#[test]
fn an_index_refuses_articles_without_their_embeddings() {
    let Some((dictionary, dependency_model)) = sources() else {
        eprintln!("skipped: no dictionary");
        return;
    };
    let directory = tempfile::tempdir().unwrap();
    let mut builder =
        Builder::create(directory.path(), meta(dictionary, dependency_model)).unwrap();
    let articles = articles();
    assert!(builder.add(&articles, &[vec![1.0, 0.0, 0.0]]).is_err());
    // An embedding of another dimension than that of the index.
    assert!(builder.add(&articles[..1], &[vec![1.0, 0.0]]).is_err());
}

#[test]
fn terms_are_the_base_forms_of_the_content_words() {
    let store = &fixture!().store;
    assert_eq!(store.terms("地震が起きました").unwrap(), ["地震", "起きる"]);
    assert!(store.terms("が").unwrap().is_empty());
}

#[test]
fn pairs_are_the_dependencies_of_the_query() {
    let store = &fixture!().store;
    assert_eq!(
        store.pairs("犬が人を噛んだ").unwrap(),
        QueryPairs {
            pairs: strings(&["人>噛む", "犬>噛む"]),
            particles: strings(&["人/を>噛む", "犬/が>噛む"]),
        }
    );
    // A pair that the query has twice is taken once.
    assert_eq!(
        store.pairs("犬が噛んだ。犬が噛んだ。").unwrap().pairs,
        ["犬>噛む"]
    );
}

#[test]
fn dependencies_put_the_article_with_the_relation_of_the_query_first() {
    let store = &fixture!().store;
    // Without the dependencies, the two articles have the same words and the same score, and
    // come in the order of their ids.
    let off = search(store, "犬が人を噛んだ", Mode::Keyword, false);
    assert_eq!(ids(&off), [15, 16]);
    let (first, second) = (
        off.results[0].keyword.as_ref().unwrap(),
        off.results[1].keyword.as_ref().unwrap(),
    );
    assert_eq!(first.score, second.score);
    assert_eq!(first.score, first.words);
    assert!(!off.dependency);
    assert!(off.pairs.is_empty());
    assert!(first.pairs.is_empty());
    let words = first.score;

    // With them, both have the two pairs without the particle, and the article where the dog
    // bites has the two with it too.
    let on = search(store, "犬が人を噛んだ", Mode::Keyword, true);
    assert_eq!(ids(&on), [16, 15]);
    assert!(on.dependency);
    let all = strings(&["人>噛む", "犬>噛む", "人/を>噛む", "犬/が>噛む"]);
    assert_eq!(on.pairs, all);
    let (first, second) = (
        on.results[0].keyword.as_ref().unwrap(),
        on.results[1].keyword.as_ref().unwrap(),
    );
    assert_eq!(first.pairs, all);
    assert_eq!(second.pairs, all[..2]);
    let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
    assert!(near(
        first.score,
        words + 2.0 * WEIGHT_PAIR + 2.0 * WEIGHT_PARTICLE
    ));
    assert!(near(second.score, words + 2.0 * WEIGHT_PAIR));
    assert!(near(first.words, words));
    assert!(near(second.words, words));
    assert_eq!((first.place, second.place), (1, 2));
}

#[test]
fn dependencies_reach_the_hybrid_through_the_keywords() {
    let store = &fixture!().store;
    let place = |result: &SearchResult, id: u64| {
        let entry = result.results.iter().find(|entry| entry.id == id).unwrap();
        entry.keyword.as_ref().unwrap().place
    };
    let on = search(store, "犬が人を噛んだ", Mode::Hybrid, true);
    assert_eq!((place(&on, 16), place(&on, 15)), (1, 2));
    assert!(on.dependency);
    let off = search(store, "犬が人を噛んだ", Mode::Hybrid, false);
    assert_eq!((place(&off, 15), place(&off, 16)), (1, 2));
}

#[test]
fn vectors_do_not_use_the_dependencies() {
    let store = &fixture!().store;
    let result = search(store, "犬が人を噛んだ", Mode::Vector, true);
    assert!(!result.dependency);
    assert!(result.pairs.is_empty());
    assert!(result.terms.is_empty());
}

#[test]
fn keywords_find_an_inflected_word() {
    let store = &fixture!().store;
    let result = search(store, "起きる", Mode::Keyword, true);
    assert_eq!(ids(&result), [11]);
    assert_eq!(
        snippet(&result.results[0]),
        [
            ("東北地方で大きな地震が", false),
            ("起き", true),
            ("た。津波の心配はない。", false)
        ]
    );
    assert!(result.results[0].vector.is_none());
}

#[test]
fn keywords_are_an_or_of_the_words() {
    let store = &fixture!().store;
    let mut found = ids(&search(store, "選挙と野球", Mode::Keyword, true));
    found.sort_unstable();
    assert_eq!(found, [12, 13]);
}

#[test]
fn keywords_without_a_content_word_find_nothing() {
    let store = &fixture!().store;
    assert!(ids(&search(store, "が", Mode::Keyword, true)).is_empty());
}

#[test]
fn an_article_found_by_its_title_shows_the_opening_of_its_text() {
    let store = &fixture!().store;
    // 事件 is in the titles of the two articles, and in neither text.
    let result = search(store, "事件", Mode::Keyword, true);
    assert_eq!(ids(&result), [15, 16]);
    assert_eq!(snippet(&result.results[0]), [("人が犬を噛んだ。", false)]);
}

#[test]
fn vectors_put_the_nearest_first() {
    let store = &fixture!().store;
    let result = search(store, "野球", Mode::Vector, true);
    let first = &result.results[0];
    assert_eq!(first.id, 13);
    assert_eq!(first.vector.as_ref().unwrap().place, 1);
    assert!(first.keyword.is_none());
    assert!(result.terms.is_empty());
    // An article that the keywords do not find has the opening of its text for a snippet.
    assert_eq!(
        snippet(first),
        [("高校野球の決勝で投手が完封した。", false)]
    );
    // The score of the vectors is the cosine similarity.
    let distance = f64::from(first.vector.as_ref().unwrap().distance);
    assert!((first.score - (1.0 - distance)).abs() < 1e-6);
    // The distances do not go down along the results.
    let distances: Vec<f32> = result
        .results
        .iter()
        .map(|entry| entry.vector.as_ref().unwrap().distance)
        .collect();
    assert!(
        distances.windows(2).all(|pair| pair[0] <= pair[1]),
        "{distances:?}"
    );
    assert_eq!(result.results.len(), 6);
}

#[test]
fn hybrid_fuses_the_two_rankings() {
    let store = &fixture!().store;
    let result = search(store, "地震", Mode::Hybrid, true);
    // The two articles with the word are the two first of both rankings.
    let mut first_two = ids(&result)[..2].to_vec();
    first_two.sort_unstable();
    assert_eq!(first_two, [11, 14]);
    for entry in &result.results[..2] {
        let keyword = entry.keyword.as_ref().unwrap().place as f64;
        let vector = entry.vector.as_ref().unwrap().place as f64;
        let expected = 1.0 / (60.0 + keyword) + 1.0 / (60.0 + vector);
        assert!((entry.score - expected).abs() < 1e-12, "{entry:?}");
    }
    // The others come from the vectors alone.
    assert_eq!(result.results.len(), 6);
    assert!(result.results[5].keyword.is_none());
}

#[test]
fn limit_cuts_the_results() {
    let store = &fixture!().store;
    let result = store
        .search(&FakeEmbedder, "地震", Mode::Hybrid, 1, true)
        .unwrap();
    assert_eq!(result.results.len(), 1);
}

#[test]
fn a_result_has_the_article() {
    let store = &fixture!().store;
    let result = search(store, "選挙", Mode::Keyword, true);
    assert_eq!(result.results.len(), 1);
    let entry = &result.results[0];
    assert_eq!(entry.title, "市長選挙");
    assert_eq!(entry.url, "https://ja.wikinews.org/?curid=12");
    assert_eq!(entry.categories, ["政治"]);
    assert_eq!(entry.created, "2024-02-01T00:00:00Z");
}

/// The status, the headers and the body of the answer of the server of the tests to a request
/// of `method` for `path`.
fn request(base: &str, method: &str, path: &str) -> (u16, ureq::http::HeaderMap, String) {
    // A status such as 400 is an answer to look at here, not an error.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .build()
        .into();
    let url = format!("{base}{path}");
    let mut response = match method {
        "GET" => agent.get(&url).call(),
        "POST" => agent.post(&url).send_empty(),
        _ => panic!("no such method in the tests: {method}"),
    }
    .unwrap();
    let body = response.body_mut().read_to_string().unwrap();
    (response.status().as_u16(), response.headers().clone(), body)
}

/// `text` percent-encoded, for a query string.
fn encoded(text: &str) -> String {
    form_urlencoded::byte_serialize(text.as_bytes()).collect()
}

fn header<'a>(headers: &'a ureq::http::HeaderMap, name: &str) -> &'a str {
    headers.get(name).unwrap().to_str().unwrap()
}

#[test]
fn the_server_serves_the_page() {
    let base = &fixture!().base;
    let (status, headers, body) = request(base, "GET", "/");
    assert_eq!(status, 200);
    assert_eq!(header(&headers, "content-type"), "text/html; charset=utf-8");
    assert_eq!(header(&headers, "x-content-type-options"), "nosniff");
    assert_eq!(header(&headers, "cache-control"), "no-store");
    assert!(body.contains("/api/search"));
}

#[test]
fn the_server_searches() {
    let base = &fixture!().base;
    let path = format!("/api/search?q={}&mode=hybrid&limit=2", encoded("地震"));
    let (status, headers, body) = request(base, "GET", &path);
    assert_eq!(status, 200);
    assert_eq!(
        header(&headers, "content-type"),
        "application/json; charset=utf-8"
    );
    let result: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(result["query"], "地震");
    assert_eq!(result["mode"], "hybrid");
    assert_eq!(result["dependency"], true);
    assert_eq!(result["terms"], json!(["地震"]));
    assert_eq!(result["pairs"], json!([]));
    let mut found: Vec<u64> = result["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["id"].as_u64().unwrap())
        .collect();
    found.sort_unstable();
    assert_eq!(found, [11, 14]);
    assert!(result["milliseconds"].is_number());
    // The form of a result: the names of the page, a snippet of pieces, and the two places.
    let entry = &result["results"][0];
    for name in [
        "id",
        "title",
        "url",
        "created",
        "categories",
        "snippet",
        "score",
    ] {
        assert!(!entry[name].is_null(), "{name}");
    }
    assert!(entry["snippet"][0][0].is_string());
    assert!(entry["snippet"][0][1].is_boolean());
    for name in ["place", "score", "words", "pairs"] {
        assert!(!entry["keyword"][name].is_null(), "keyword.{name}");
    }
    for name in ["place", "distance"] {
        assert!(!entry["vector"][name].is_null(), "vector.{name}");
    }
}

#[test]
fn the_server_gives_null_for_a_ranking_without_the_article() {
    let base = &fixture!().base;
    let path = format!("/api/search?q={}&mode=keyword", encoded("選挙"));
    let result: Value = serde_json::from_str(&request(base, "GET", &path).2).unwrap();
    let entry = &result["results"][0];
    assert_eq!(entry["id"], 12);
    assert!(entry["vector"].is_null());
    assert!(entry.as_object().unwrap().contains_key("vector"));
}

#[test]
fn the_server_tells_what_the_index_has() {
    let base = &fixture!().base;
    let (status, _, body) = request(base, "GET", "/api/info");
    assert_eq!(status, 200);
    let info: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        info,
        json!({"articles": 6, "dump": "20240101", "model": "fake", "revision": ""})
    );
}

#[test]
fn the_server_turns_the_dependencies_on_and_off() {
    let base = &fixture!().base;
    let path = format!("/api/search?q={}&mode=keyword", encoded("犬が人を噛んだ"));
    let order = |path: &str| {
        let result: Value = serde_json::from_str(&request(base, "GET", path).2).unwrap();
        let ids: Vec<u64> = result["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["id"].as_u64().unwrap())
            .collect();
        (result["dependency"].as_bool().unwrap(), ids)
    };
    assert_eq!(order(&path), (true, vec![16, 15]));
    assert_eq!(
        order(&format!("{path}&dependency=on")),
        (true, vec![16, 15])
    );
    assert_eq!(
        order(&format!("{path}&dependency=off")),
        (false, vec![15, 16])
    );
}

#[test]
fn the_server_refuses_a_bad_request() {
    let base = &fixture!().base;
    for path in [
        "/api/search?q=",
        "/api/search?q=a&limit=0",
        "/api/search?q=a&dependency=false",
    ] {
        let (status, headers, body) = request(base, "GET", path);
        assert_eq!(status, 400, "{path}");
        assert_eq!(
            header(&headers, "content-type"),
            "application/json; charset=utf-8"
        );
        let answer: Value = serde_json::from_str(&body).unwrap();
        assert!(answer["error"].is_string(), "{path}");
    }
}

#[test]
fn the_server_does_not_find_another_path() {
    let base = &fixture!().base;
    for path in [
        "/../Cargo.toml",
        "/static/index.html",
        "/api",
        "/api/search/",
    ] {
        assert_eq!(request(base, "GET", path).0, 404, "{path}");
    }
}

#[test]
fn the_server_has_no_other_method_than_get() {
    let base = &fixture!().base;
    assert_eq!(request(base, "POST", "/api/info").0, 501);
}

/// The path of the page, which the server reads at each request.
#[test]
fn the_page_is_a_file_of_the_example() {
    let page: PathBuf = example().join("static").join("index.html");
    assert!(page.is_file());
}
