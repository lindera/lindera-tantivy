//! Serves a page and a JSON API that search the articles of Wikinews in the index that the
//! program `index` made, by keywords, by vectors, and by the hybrid of the two.
//!
//! Run it from the root of the repository, after `index`:
//!
//! ```shell
//! cargo run --release --manifest-path examples/wikinews/Cargo.toml --bin server
//! ```
//!
//! Then open <http://127.0.0.1:8000/>. The module `server` of the library has the API, and
//! how a request is answered.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, thread};

use clap::Parser;
use lindera_tantivy_wikinews::embedder::CandleEmbedder;
use lindera_tantivy_wikinews::server::{Application, make_server, serve};
use lindera_tantivy_wikinews::{Result, Store, resources};

/// The number of threads that answer the requests. A search by keywords takes a few
/// milliseconds; with some threads, one that takes longer does not keep the others waiting.
const THREADS: usize = 4;

/// Serves a page and a JSON API that search the articles of Wikinews in the index of the
/// program `index`.
#[derive(Parser)]
struct Arguments {
    /// The index of the program index (default: examples/wikinews/data/index)
    #[arg(long)]
    index: Option<PathBuf>,

    /// The address to listen on. 127.0.0.1 is the loopback address: the server is reached
    /// from this machine alone. With 0.0.0.0 it listens on every address of the machine, and
    /// others on the network can reach it; the example has no authentication, so do that on
    /// a network you trust alone.
    #[arg(long, default_value = "127.0.0.1")]
    host: String,

    /// The port to listen on
    #[arg(long, default_value_t = 8000)]
    port: u16,
}

fn run(arguments: Arguments) -> Result<()> {
    // `CARGO_MANIFEST_DIR` is the directory of the `Cargo.toml` of the example, which cargo
    // gives to the compiler: the page and the data are beside it.
    let example = Path::new(env!("CARGO_MANIFEST_DIR"));
    let data = example.join("data");
    let index = arguments.index.unwrap_or_else(|| data.join("index"));
    if !index.is_dir() {
        return Err(format!(
            "no index at {}: make it with the program index first",
            index.display()
        )
        .into());
    }
    // The index names the dictionary, the model of the dependency filter and the embedding
    // model that it was made with, so the server reads the texts and embeds a query as
    // `index` did.
    let store = Store::open(&index)?;
    let meta = store.meta().clone();
    let model = resources::model_directory(&meta.model, &meta.revision, &data)?;
    if !model.is_dir() {
        return Err(format!(
            "no embedding model at {}: make the index with the program index first",
            model.display()
        )
        .into());
    }
    // The model is loaded once, here; every search then uses it.
    let embedder = CandleEmbedder::load(
        &model,
        &meta.query_prefix,
        &meta.document_prefix,
        meta.max_tokens,
        // A search embeds one query; the pool for the documents is not used.
        1,
    )?;
    let application = Application::new(
        store,
        Box::new(embedder),
        example.join("static").join("index.html"),
    );
    let server = make_server(&arguments.host, arguments.port)?;
    let info = application.info();
    println!(
        "{} articles of the dump {}, embedded with {}",
        info.articles, info.dump, info.model
    );
    println!("Listening on http://{}/", server.server_addr());

    // The threads answer requests until Ctrl+C ends the program. A scope lets them borrow the
    // server and the application, and waits for them at its end.
    thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| serve(&server, &application));
        }
    });
    Ok(())
}

fn main() -> ExitCode {
    // candle spreads the computation of one text over the cores unless this environment
    // variable is 1, and for a text as short as a query that costs more than it gains: a
    // search by vectors takes 25 milliseconds with the threads of candle, and 9 on one. The
    // threads of the server answer several requests at once anyway. Changing the environment
    // is `unsafe` because another thread could be reading it at the same moment; here, at
    // the start of `main`, there is no other thread yet. A value that the user set is left
    // as it is.
    if env::var_os("RAYON_NUM_THREADS").is_none() {
        unsafe { env::set_var("RAYON_NUM_THREADS", "1") };
    }
    match run(Arguments::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
