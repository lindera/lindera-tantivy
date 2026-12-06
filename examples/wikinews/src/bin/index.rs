//! Downloads the dump of the search index of the Japanese Wikinews, and makes the index that
//! the program `server` searches: the articles, their words and their dependency pairs in a
//! Tantivy index with `LinderaTokenizer`, and their embeddings.
//!
//! The dump is the latest of <https://dumps.wikimedia.org/other/cirrus_search_index/>, which
//! has the text of each article without its markup. It is kept in `examples/wikinews/data/`,
//! and is not downloaded again when it is there; `--dump` gives files that are at hand
//! instead.
//!
//! The tokenizer needs a dictionary, and the dependency filter a model. The program downloads
//! both, IPADIC and the model for it, from the release of Lindera of the version that it was
//! built with, into `examples/wikinews/data/` too. So the build needs neither inside it.
//!
//! Run it from the root of the repository:
//!
//! ```shell
//! cargo run --release --manifest-path examples/wikinews/Cargo.toml --bin index
//! ```
//!
//! What it does, in the order of `run`:
//!
//! 1. finds the latest dump in the listing of the server, and downloads it;
//! 2. downloads the dictionary and the model of the dependency filter;
//! 3. reads the articles out of the dump;
//! 4. downloads and loads the embedding model;
//! 5. makes the index, and for each article writes the document, with the words and the
//!    dependency pairs of its title and its text, and its embedding.
//!
//! Indexing is the slow part, done once; a search then reads what was prepared here.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use std::{env, fs, thread};

use clap::Parser;
use lindera_tantivy_wikinews::embedder::{CandleEmbedder, Embedder};
use lindera_tantivy_wikinews::resources::{self, USER_AGENT};
use lindera_tantivy_wikinews::{
    Builder, DOCUMENT_PREFIX, EMBEDDED, MODEL, Meta, QUERY_PREFIX, REVISION, Result, Store,
    document_text,
};

/// The longest input of the embedding model, in tokens: the rest of a longer article is not
/// embedded. With 2048, 13 of the 4,111 articles of the dump of 20261129 are cut; with 512,
/// more than half of them would be.
const MAX_TOKENS: usize = 2048;

/// The number of articles that are embedded and written at a time. After each chunk, the
/// program commits and prints how far it is.
const CHUNK: usize = 256;

/// Where the downloads and the index go: `examples/wikinews/data/`. `CARGO_MANIFEST_DIR` is
/// the directory of the `Cargo.toml` of the example, which cargo gives to the compiler.
fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data")
}

/// Downloads the dump of the Japanese Wikinews, and makes the index that the program `server`
/// searches.
#[derive(Parser)]
struct Arguments {
    /// The index to make (default: examples/wikinews/data/index)
    #[arg(long)]
    index: Option<PathBuf>,

    /// The files of a dump at hand, instead of a download
    #[arg(long, num_args = 1..)]
    dump: Vec<PathBuf>,

    /// The embedding model, a model of the architecture ModernBERT on the Hugging Face Hub
    #[arg(long, default_value = MODEL)]
    model: String,

    /// The revision of the model (default: a fixed one for the default model, main for another)
    #[arg(long)]
    revision: Option<String>,

    /// What the model wants before a query
    #[arg(long, default_value = QUERY_PREFIX)]
    query_prefix: String,

    /// What the model wants before a document
    #[arg(long, default_value = DOCUMENT_PREFIX)]
    document_prefix: String,

    /// The longest input of the model, in tokens
    #[arg(long, default_value_t = MAX_TOKENS)]
    max_tokens: usize,

    /// Index the first articles of the dump alone, to try the example
    #[arg(long)]
    limit: Option<usize>,

    /// The version of Lindera whose dictionary and dependency model are downloaded (default:
    /// that of the build)
    #[arg(long)]
    lindera_version: Option<String>,

    /// The directory of a dictionary at hand, or embedded://ipadic for a build with the feature
    /// embedded, instead of a download
    #[arg(long)]
    dictionary: Option<String>,

    /// The file of a model of the dependency filter at hand, or embedded://ipadic for a build
    /// with the feature embedded, instead of a download
    #[arg(long)]
    dependency_model: Option<String>,

    /// The User-Agent of the downloads
    #[arg(long, default_value = USER_AGENT)]
    user_agent: String,

    /// The number of articles that are embedded at the same time (default: the number of
    /// cores). Each takes memory: the whole dump takes about 4.4 GB with 32
    #[arg(long, value_parser = clap::value_parser!(usize))]
    threads: Option<usize>,

    /// Make the index again when it is there already
    #[arg(long)]
    force: bool,
}

/// `path` as it is for [`EMBEDDED`], and as an absolute path otherwise: a path that is not
/// absolute would be read from the directory where a program runs, which is not always the
/// same for `index` and for `server`.
fn absolute(path: &str) -> Result<String> {
    if path == EMBEDDED {
        return Ok(path.to_string());
    }
    let absolute = fs::canonicalize(path).map_err(|error| format!("{path}: {error}"))?;
    Ok(absolute
        .to_str()
        .ok_or_else(|| format!("{path} is not a path of UTF-8"))?
        .to_string())
}

fn run(arguments: Arguments) -> Result<()> {
    let data = data();
    let index = arguments.index.unwrap_or_else(|| data.join("index"));
    if index.exists() && !arguments.force {
        return Err(format!(
            "{} is there already: give --force to make it again",
            index.display()
        )
        .into());
    }
    let revision = arguments.revision.unwrap_or_else(|| {
        if arguments.model == MODEL {
            REVISION.to_string()
        } else {
            "main".to_string()
        }
    });

    let paths = if arguments.dump.is_empty() {
        let (_, urls) = resources::latest_dump(&arguments.user_agent)?;
        urls.iter()
            .map(|url| resources::download(url, &data, &arguments.user_agent))
            .collect::<Result<Vec<PathBuf>>>()?
    } else {
        arguments.dump
    };
    let dump = paths
        .first()
        .map(|path| resources::dump_date(path))
        .unwrap_or_default();

    // The dictionary and the model: those that were given, or else those of the release of
    // Lindera. The index names them, so that `server` finds them without being told.
    let (mut dictionary, mut dependency_model) = (arguments.dictionary, arguments.dependency_model);
    if dictionary.is_none() || dependency_model.is_none() {
        // `lindera::get_version()` is the version of Lindera that this program was built
        // with, which is the one whose dictionary it can read.
        let version = arguments
            .lindera_version
            .unwrap_or_else(|| lindera::get_version().to_string());
        let downloaded = resources::lindera_resources(
            &version,
            &data,
            &arguments.user_agent,
            dictionary.is_none(),
            dependency_model.is_none(),
        )?;
        let path = |path: PathBuf| path.to_str().map(str::to_string);
        dictionary = dictionary.or_else(|| path(downloaded.0));
        dependency_model = dependency_model.or_else(|| path(downloaded.1));
    }
    let dictionary = absolute(&dictionary.ok_or("the path of the dictionary is not UTF-8")?)?;
    let dependency_model =
        absolute(&dependency_model.ok_or("the path of the dependency model is not UTF-8")?)?;

    let mut articles = resources::articles(&paths)?;
    if let Some(limit) = arguments.limit {
        articles.truncate(limit);
    }
    println!("{} articles", articles.len());

    // As many articles at a time as the machine has cores, unless told otherwise.
    let threads = match arguments.threads {
        Some(threads) => threads,
        None => thread::available_parallelism()?.get(),
    };
    println!("Loading {}, for {threads} threads", arguments.model);
    let model =
        resources::embedding_model(&arguments.model, &revision, &data, &arguments.user_agent)?;
    let embedder = CandleEmbedder::load(
        &model,
        &arguments.query_prefix,
        &arguments.document_prefix,
        arguments.max_tokens,
        threads,
    )?;

    // The index is made under another name, and takes its own when it is complete. With
    // --force, the one that is there is replaced at that moment: a server that has it open
    // goes on reading the old files until it is started again.
    let mut name = index.clone().into_os_string();
    name.push(".part");
    let partial = PathBuf::from(name);
    if partial.exists() {
        fs::remove_dir_all(&partial)?;
    }
    let mut builder = Builder::create(
        &partial,
        Meta {
            dump,
            model: arguments.model,
            revision,
            query_prefix: arguments.query_prefix,
            document_prefix: arguments.document_prefix,
            max_tokens: arguments.max_tokens,
            dictionary,
            dependency_model,
            dimension: embedder.dimension(),
        },
    )?;

    let started = Instant::now();
    let mut done = 0;
    for chunk in articles.chunks(CHUNK) {
        // Embedding is where most of the time goes: the model reads every article. Splitting
        // the texts into words and parsing their dependencies, which Tantivy does in its own
        // threads, takes less.
        let texts: Vec<String> = chunk.iter().map(document_text).collect();
        let embeddings = embedder.documents(&texts)?;
        builder.add(chunk, &embeddings)?;
        builder.commit()?;
        done += chunk.len();
        println!(
            "{done} / {} in {:.0} s",
            articles.len(),
            started.elapsed().as_secs_f64()
        );
    }
    builder.finish()?;

    // The parts have to agree: one document and one embedding for each article. The number
    // of different dependency pairs tells that the fields of the pairs were filled.
    let store = Store::open(&partial)?;
    let (documents, embeddings, pairs) = (
        store.articles(),
        store.vectors().len(),
        store.different_pairs()?,
    );
    // The files are closed before the directory is renamed.
    drop(store);
    if index.exists() {
        fs::remove_dir_all(&index)?;
    }
    fs::rename(&partial, &index)?;
    println!(
        "{}: {documents} articles, {embeddings} embeddings, {pairs} different dependency pairs",
        index.display()
    );
    Ok(())
}

fn main() -> ExitCode {
    // The program embeds one article on each core, so candle should not spread the
    // computation of one article over the cores as well: see `CandleEmbedder::load`. candle
    // has no setting for that but this environment variable, which it reads at each
    // computation. Changing the environment is `unsafe` because another thread could be
    // reading it at the same moment; here, at the start of `main`, there is no other thread
    // yet. A value that the user set is left as it is.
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
