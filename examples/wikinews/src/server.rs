//! The HTTP server: a page and a JSON API that search the articles of Wikinews in the index
//! that the program `index` made.
//!
//! - `GET /`: the page;
//! - `GET /api/search?q=<query>&mode=<keyword|vector|hybrid>&dependency=<on|off>&limit=<1 to 50>`:
//!   the results; with `dependency=on`, which is the default, the keywords count the
//!   dependency pairs of the query too;
//! - `GET /api/info`: the number of the articles, the dump and the embedding model of the
//!   index.
//!
//! The server is made with tiny_http, a small HTTP server, for a demonstration on one
//! machine: it listens on the loopback address unless it is told otherwise, and has no
//! authentication.
//!
//! How a request is answered, from the top to the bottom of this file:
//!
//! 1. [`serve`] takes a request from the server.
//! 2. [`answer`] looks at the method and at the path of the URL.
//! 3. For `/api/search`, [`parameters`] reads and checks the query string, and
//!    [`Application::search`] runs the search of the library.
//! 4. `serve` writes the answer, the result as JSON. The page (`static/index.html`) asks for
//!    it with `fetch`, and draws the results.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;
use serde_json::json;
use tiny_http::{Header, Response, Server};

use crate::embedder::Embedder;
use crate::{Mode, Result, SearchResult, Store};

/// The number of results of a search without `limit`, the largest that `limit` can ask for,
/// and the longest query, in characters. A server should not do as much work as a request
/// asks for without a bound: anyone who can reach it could keep it busy.
pub const DEFAULT_LIMIT: usize = 10;
pub const MAX_LIMIT: usize = 50;
pub const MAX_QUERY: usize = 500;

/// The types of the answers.
const HTML: &str = "text/html; charset=utf-8";
const JSON: &str = "application/json; charset=utf-8";

/// A request that the API cannot answer, with a message for its sender.
///
/// The server turns it into the status 400 (Bad Request), which tells the sender that the
/// request is wrong, not the server.
#[derive(Debug, PartialEq)]
pub struct BadRequest(pub String);

/// What a request for a search asks for.
#[derive(Debug, PartialEq)]
pub struct Parameters {
    pub query: String,
    pub mode: Mode,
    pub limit: usize,
    pub dependency: bool,
}

/// The query, the way to search, the number of results, and whether to use the dependencies,
/// that a request for a search asks for, or [`BadRequest`].
///
/// `query_string` is what follows the `?` of the URL, such as
/// `q=%E5%9C%B0%E9%9C%87&mode=keyword`. Everything in it comes from outside, so each value is
/// checked before it is used.
pub fn parameters(query_string: &str) -> std::result::Result<Parameters, BadRequest> {
    let bad = |message: String| Err(BadRequest(message));
    // `form_urlencoded::parse` decodes the percent-encoding (%E5%9C%B0 is 地) and gives the
    // pairs of a name and a value. A name can come more than once: its first value is taken.
    let value = |name: &str| {
        form_urlencoded::parse(query_string.as_bytes())
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    let query = value("q").unwrap_or_default().trim().to_string();
    if query.is_empty() {
        return bad("the parameter q is empty".to_string());
    }
    if query.chars().count() > MAX_QUERY {
        return bad(format!(
            "the parameter q is longer than {MAX_QUERY} characters"
        ));
    }
    let Ok(mode) = value("mode").as_deref().unwrap_or("hybrid").parse::<Mode>() else {
        return bad(format!(
            "the parameter mode is not one of {}",
            Mode::NAMES.join(", ")
        ));
    };
    let limit = match value("limit") {
        None => DEFAULT_LIMIT,
        Some(limit) => match limit.parse::<usize>() {
            Ok(limit) => limit,
            Err(_) => return bad("the parameter limit is not a number".to_string()),
        },
    };
    if !(1..=MAX_LIMIT).contains(&limit) {
        return bad(format!(
            "the parameter limit is not between 1 and {MAX_LIMIT}"
        ));
    }
    // A switch has two values, and anything else is refused, not taken for one of them: a
    // sender who writes `dependency=false` should learn that it is not understood, and not
    // get the results of `on` without a word.
    let dependency = match value("dependency").as_deref().unwrap_or("on") {
        "on" => true,
        "off" => false,
        _ => return bad("the parameter dependency is not on or off".to_string()),
    };
    Ok(Parameters {
        query,
        mode,
        limit,
        dependency,
    })
}

/// What `GET /api/info` tells: the number of the articles, the dump and the embedding model
/// of the index.
#[derive(Debug, PartialEq, Serialize)]
pub struct Info {
    pub articles: u64,
    pub dump: String,
    pub model: String,
    pub revision: String,
}

/// The index and the embedding model, which the threads of the server share.
///
/// The server answers the requests in several threads, with one index and one model. Both
/// can be used from several threads at once: a search reads the index and changes nothing,
/// so the threads need no lock, and none of them waits for another.
pub struct Application {
    store: Store,
    embedder: Box<dyn Embedder>,
    /// The file of the page.
    page: PathBuf,
}

impl Application {
    /// The application that searches `store` with `embedder`, and serves the file `page`.
    pub fn new(store: Store, embedder: Box<dyn Embedder>, page: PathBuf) -> Self {
        Application {
            store,
            embedder,
            page,
        }
    }

    /// The results of a search, with the time that it took, in milliseconds.
    pub fn search(&self, parameters: &Parameters) -> Result<SearchResult> {
        // `Instant` is a clock for measuring durations: it never goes backwards when the
        // clock of the machine is set.
        let started = Instant::now();
        let mut result = self.store.search(
            self.embedder.as_ref(),
            &parameters.query,
            parameters.mode,
            parameters.limit,
            parameters.dependency,
        )?;
        // To a tenth of a millisecond.
        let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
        result.milliseconds = Some((milliseconds * 10.0).round() / 10.0);
        Ok(result)
    }

    /// What the index has.
    pub fn info(&self) -> Info {
        let meta = self.store.meta();
        Info {
            articles: self.store.articles(),
            dump: meta.dump.clone(),
            model: meta.model.clone(),
            revision: meta.revision.clone(),
        }
    }
}

/// An answer to a request: the status, the type of the body, and the body.
#[derive(Debug, PartialEq)]
pub struct Answer {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

impl Answer {
    /// An answer with `value` as JSON. serde_json keeps the Japanese text as it is, in UTF-8.
    fn json(status: u16, value: &impl Serialize) -> Self {
        match serde_json::to_vec(value) {
            Ok(body) => Answer {
                status,
                content_type: JSON,
                body,
            },
            Err(_) => Answer::error(500, "the answer cannot be written"),
        }
    }

    /// An answer that tells what was wrong, as JSON.
    fn error(status: u16, message: &str) -> Self {
        Answer {
            status,
            content_type: JSON,
            body: json!({ "error": message }).to_string().into_bytes(),
        }
    }
}

/// The answer of `application` to a request of `method` for `url`, the path and the query
/// string of the request, such as `/api/search?q=...`.
pub fn answer(application: &Application, method: &str, url: &str) -> Answer {
    // The status 501 (Not Implemented) for a method that the server does not have, such as
    // POST: nothing here changes anything, so GET is all there is.
    if method != "GET" {
        return Answer::error(501, "the method is not supported");
    }
    let (path, query_string) = url.split_once('?').unwrap_or((url, ""));
    // The paths that the server knows are compared as whole strings, and the one file that it
    // serves has a fixed path. No path of a request is ever joined to a directory, so a
    // request such as `/../Cargo.toml` cannot read another file.
    let result: Result<Answer> = match path {
        "/" => fs::read(&application.page)
            .map(|body| Answer {
                status: 200,
                content_type: HTML,
                body,
            })
            .map_err(Into::into),
        "/api/search" => match parameters(query_string) {
            Ok(parameters) => application
                .search(&parameters)
                .map(|result| Answer::json(200, &result)),
            Err(BadRequest(message)) => Ok(Answer::error(400, &message)),
        },
        "/api/info" => Ok(Answer::json(200, &application.info())),
        _ => Ok(Answer::error(404, "not found")),
    };
    result.unwrap_or_else(|error| {
        // Anything else is a fault of the server: the status 500. Its cause goes to the log,
        // not to the sender, who has no use for the details of the inside.
        eprintln!("{url}: {error}");
        Answer::error(500, "the search failed")
    })
}

/// A server that listens on `host` and `port`; the port 0 takes a free one.
pub fn make_server(host: &str, port: u16) -> Result<Server> {
    Server::http((host, port))
}

/// Answers the requests that `server` receives, one after another, until the server is
/// unblocked. Several threads can each run this function on the same server, so that a slow
/// request does not keep the others waiting.
pub fn serve(server: &Server, application: &Application) {
    for request in server.incoming_requests() {
        let answer = answer(application, request.method().as_str(), request.url());
        let mut response = Response::from_data(answer.body).with_status_code(answer.status);
        // tiny_http writes the status line and the length of the body, by which the client
        // knows where the body ends. The headers here are the type of the body; one that
        // tells the browser to believe that type, and not to guess one from the body; and
        // one that tells it not to keep the page and the results, so that a page edited
        // while the server runs is seen at the next load.
        for (name, value) in [
            ("Content-Type", answer.content_type),
            ("X-Content-Type-Options", "nosniff"),
            ("Cache-Control", "no-store"),
        ] {
            if let Ok(header) = Header::from_bytes(name, value) {
                response.add_header(header);
            }
        }
        // A client that went away before the answer is no fault of the server.
        if let Err(error) = request.respond(response) {
            eprintln!("{error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_parameters() {
        assert_eq!(
            parameters("q=%E5%9C%B0%E9%9C%87&mode=keyword&limit=3&dependency=off"),
            Ok(Parameters {
                query: "地震".to_string(),
                mode: Mode::Keyword,
                limit: 3,
                dependency: false,
            })
        );
        assert_eq!(
            parameters("q=a"),
            Ok(Parameters {
                query: "a".to_string(),
                mode: Mode::Hybrid,
                limit: DEFAULT_LIMIT,
                dependency: true,
            })
        );
        // The first value of a name is taken, and the spaces around a query are not part of
        // it.
        assert_eq!(parameters("q=+a+&q=b&limit=50").unwrap().query, "a");
        assert_eq!(parameters("q=a&limit=50").unwrap().limit, MAX_LIMIT);
        assert!(parameters("q=a&dependency=on").unwrap().dependency);
    }

    #[test]
    fn refuses_what_it_cannot_answer() {
        let long = format!("q={}", "a".repeat(MAX_QUERY + 1));
        let refused: Vec<&str> = [
            "",
            "q=+",
            "q=a&mode=other",
            "q=a&limit=0",
            "q=a&limit=51",
            "q=a&limit=x",
            "q=a&limit=-1",
            "q=a&dependency=false",
            long.as_str(),
        ]
        .into_iter()
        .filter(|query_string| parameters(query_string).is_ok())
        .collect();
        assert!(refused.is_empty(), "not refused: {refused:?}");
        // The longest query that is not refused has MAX_QUERY characters, not bytes.
        let longest = format!("q={}", "地".repeat(MAX_QUERY));
        assert!(parameters(&longest).is_ok());
    }
}
