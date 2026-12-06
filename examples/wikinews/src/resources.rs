//! What the program `index` downloads: the dump of Wikinews, the dictionary and the model of
//! the dependency filter of Lindera, and the embedding model. Each is kept in the directory of
//! the data, and is not downloaded again when it is there.

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

use bzip2::read::MultiBzDecoder;

use crate::dump::read_dump;
use crate::embedder::MODEL_FILES;
use crate::{Article, Result};

/// The listing of the dumps, by date, and the search index of the articles of the Japanese
/// Wikinews.
pub const DUMPS: &str = "https://dumps.wikimedia.org/other/cirrus_search_index/";
pub const INDEX: &str = "jawikinews_content";

/// What the program tells the servers that it is. The sites of Wikimedia ask a program to say
/// what it is in the header User-Agent, and may refuse one that does not. If you run the
/// example often, give your own with `--user-agent`, with a way to reach you.
pub const USER_AGENT: &str =
    "wikinews-search-example/1.0 (a program that downloads one dump of jawikinews)";

/// The files that Lindera publishes with each of its releases. Among them are its
/// dictionaries, built, and the models of its dependency filter, one for each dictionary. A
/// dictionary and the code that reads it have to be of the same version: the format of the
/// files may change from one to the next.
const RELEASES: &str = "https://github.com/lindera/lindera/releases/download";

/// Where the Hugging Face Hub has the files of the models.
const HUB: &str = "https://huggingface.co";

/// The response to a GET of `url`.
fn fetch(
    url: &str,
    user_agent: &str,
) -> std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    ureq::get(url).header("User-Agent", user_agent).call()
}

/// The text of the page at `url`, or `None` when the server has no such page (the status 404).
fn page(url: &str, user_agent: &str) -> Result<Option<String>> {
    match fetch(url, user_agent) {
        Ok(mut response) => Ok(Some(response.body_mut().read_to_string()?)),
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        Err(error) => Err(format!("{url}: {error}").into()),
    }
}

/// The addresses that the links of a page of HTML lead to: what is between `href="` and the
/// next `"`.
///
/// A listing of a directory on a web server is a page with one link for each entry, so this
/// is enough to read one; a page of any other kind would want a parser of HTML.
fn links(html: &str) -> Vec<&str> {
    html.split("href=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .collect()
}

/// The dates among `links`, the latest first: the links of eight digits and a slash, such as
/// `20261129/`. As strings of the same length, they sort in the order of time.
fn dates<'a>(links: &[&'a str]) -> Vec<&'a str> {
    let mut dates: Vec<&str> = links
        .iter()
        .filter_map(|link| link.strip_suffix('/'))
        .filter(|date| date.len() == 8 && date.bytes().all(|byte| byte.is_ascii_digit()))
        .collect();
    dates.sort_unstable();
    dates.dedup();
    dates.reverse();
    dates
}

/// The names of the files of the dump of `date` among `links`, such as
/// `jawikinews_content-20261129-00000.json.bz2`, in their order.
fn dump_files<'a>(links: &[&'a str], date: &str) -> Vec<&'a str> {
    let prefix = format!("{INDEX}-{date}-");
    let mut files: Vec<&str> = links
        .iter()
        .copied()
        .filter(|link| {
            link.strip_prefix(prefix.as_str())
                .and_then(|rest| rest.strip_suffix(".json.bz2"))
                .is_some_and(|number| {
                    number.len() == 5 && number.bytes().all(|byte| byte.is_ascii_digit())
                })
        })
        .collect();
    files.sort_unstable();
    files.dedup();
    files
}

/// The date of the latest complete dump of the index, and the URLs of its files.
///
/// The server keeps the dumps of the last weeks, each in a directory named by its date, such
/// as `20261129/`, so the address of the latest changes every week. The program reads the
/// listing of the directories, and tries the dates from the latest.
pub fn latest_dump(user_agent: &str) -> Result<(String, Vec<String>)> {
    let listing = page(DUMPS, user_agent)?.ok_or_else(|| format!("no page at {DUMPS}"))?;
    for date in dates(&links(&listing)) {
        // %3D is the `=` of the name of the directory, `index_name=jawikinews_content`,
        // percent-encoded as a URL wants it.
        let directory = format!("{DUMPS}{date}/index_name%3D{INDEX}/");
        let Some(files) = page(&directory, user_agent)? else {
            continue;
        };
        let links = links(&files);
        let names = dump_files(&links, date);
        // The dump of a date is complete when its directory has the file _SUCCESS.
        if !names.is_empty() && links.contains(&"_SUCCESS") {
            let urls = names
                .iter()
                .map(|name| format!("{directory}{name}"))
                .collect();
            return Ok((date.to_string(), urls));
        }
    }
    Err(format!("no complete dump of {INDEX} under {DUMPS}").into())
}

/// Downloads the file at `url` into `directory`, unless it is there, and gives its path.
pub fn download(url: &str, directory: &Path, user_agent: &str) -> Result<PathBuf> {
    fs::create_dir_all(directory)?;
    let name = url.rsplit('/').next().unwrap_or_default();
    if name.is_empty() {
        return Err(format!("{url} names no file").into());
    }
    let path = directory.join(name);
    if path.is_file() {
        println!("{} is there already", path.display());
        return Ok(path);
    }
    println!("Downloading {url}");
    // The file is written under another name, and renamed when it is whole: a download that
    // is interrupted then leaves no file that looks complete. `io::copy` reads and writes it
    // piece by piece, so that a large file does not have to fit in memory.
    let partial = directory.join(format!("{name}.part"));
    let response = fetch(url, user_agent).map_err(|error| format!("{url}: {error}"))?;
    io::copy(
        &mut response.into_body().into_reader(),
        &mut File::create(&partial)?,
    )?;
    fs::rename(&partial, &path)?;
    Ok(path)
}

/// Where the dictionary and the model of the dependency filter of Lindera `version` are, once
/// [`lindera_resources`] has downloaded them into `directory`: for the dictionary a directory,
/// for the model a file.
pub fn resource_paths(version: &str, directory: &Path) -> (PathBuf, PathBuf) {
    let unpacked = directory.join(format!("lindera-{version}"));
    (
        unpacked.join("lindera-ipadic"),
        unpacked
            .join("lindera-dependency-ipadic")
            .join("dependency.model"),
    )
}

/// Downloads the dictionary, IPADIC, and the model of the dependency filter for it, of Lindera
/// `version`, into `directory`, but for what is there, and gives their paths. `dictionary` and
/// `model` tell which of the two to download: the caller has the other at hand.
pub fn lindera_resources(
    version: &str,
    directory: &Path,
    user_agent: &str,
    dictionary: bool,
    model: bool,
) -> Result<(PathBuf, PathBuf)> {
    // The version goes into an address and into a path.
    if !is_name(version) {
        return Err(format!("not a version of Lindera: {version}").into());
    }
    let paths = resource_paths(version, directory);
    let archives = [
        (
            format!("lindera-ipadic-{version}.zip"),
            &paths.0,
            dictionary,
        ),
        (
            format!("lindera-dependency-ipadic-{version}.zip"),
            &paths.1,
            model,
        ),
    ];
    for (archive, path, wanted) in archives {
        if !wanted {
            continue;
        }
        if path.exists() {
            println!("{} is there already", path.display());
            continue;
        }
        let url = format!("{RELEASES}/v{version}/{archive}");
        let downloaded = download(&url, directory, user_agent).map_err(|error| {
            format!("{error}. Is {version} the version of Lindera of the build? --lindera-version gives another")
        })?;
        // An archive of ZIP holds files under their paths. `extract` writes them under the
        // directory it is given, and refuses a path that would lead out of it, such as one
        // with `..`.
        zip::ZipArchive::new(File::open(&downloaded)?)?
            .extract(directory.join(format!("lindera-{version}")))?;
        if !path.exists() {
            return Err(format!("{} has no {}", downloaded.display(), path.display()).into());
        }
    }
    Ok(paths)
}

/// Whether `name` is made of letters, digits, `.`, `_` and `-` alone, and is not `.` or `..`:
/// a name that is one part of a path, and of an address, and nothing else.
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "._-".contains(character))
}

/// Where the files of the embedding `model` at `revision` are, once [`embedding_model`] has
/// downloaded them into `directory`.
///
/// The name of a model is that of its author and its own, such as `cl-nagoya/ruri-v3-30m`. A
/// revision is a commit of the repository of the model, or a branch such as `main`: with a
/// commit, the files are the same whenever they are downloaded.
pub fn model_directory(model: &str, revision: &str, directory: &Path) -> Result<PathBuf> {
    // The name and the revision go into an address and into a path, so each part has to be a
    // name and nothing else.
    let parts: Vec<&str> = model.split('/').collect();
    if parts.len() != 2 || !parts.iter().all(|part| is_name(part)) || !is_name(revision) {
        return Err(format!(
            "not a model and a revision of the Hugging Face Hub: {model} {revision}"
        )
        .into());
    }
    Ok(directory
        .join("model")
        .join(parts.join("--"))
        .join(revision))
}

/// Downloads the files of the embedding `model` at `revision` from the Hugging Face Hub into
/// `directory`, but for those that are there, and gives the directory that has them.
pub fn embedding_model(
    model: &str,
    revision: &str,
    directory: &Path,
    user_agent: &str,
) -> Result<PathBuf> {
    let directory = model_directory(model, revision, directory)?;
    for file in MODEL_FILES {
        download(
            &format!("{HUB}/{model}/resolve/{revision}/{file}"),
            &directory,
            user_agent,
        )?;
    }
    Ok(directory)
}

/// The articles of the files of a dump, compressed with bzip2 or not.
pub fn articles(paths: &[PathBuf]) -> Result<Vec<Article>> {
    let mut articles = Vec::new();
    for path in paths {
        let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
        // The decoder reads a compressed file as it decompresses it, without writing the
        // decompressed file anywhere. A file of bzip2 can be several compressed streams one
        // after another, which `MultiBzDecoder` reads as one.
        let reader: Box<dyn Read> = if path.extension().is_some_and(|extension| extension == "bz2")
        {
            Box::new(MultiBzDecoder::new(file))
        } else {
            Box::new(file)
        };
        let lines = BufReader::new(reader)
            .lines()
            .collect::<io::Result<Vec<String>>>()?;
        for article in read_dump(&lines) {
            articles.push(article?);
        }
    }
    Ok(articles)
}

/// The date of a dump in the name of one of its files, such as `20261129` in
/// `jawikinews_content-20261129-00000.json.bz2`, or nothing.
pub fn dump_date(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .into_iter()
        .flat_map(|name| name.split('-'))
        .find(|part| part.len() == 8 && part.bytes().all(|byte| byte.is_ascii_digit()))
        .unwrap_or_default()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = r#"<a href="../">../</a>
<a href="20261122/">20261122/</a>
<a href="20261129/">20261129/</a>
<a href="readme.txt">readme.txt</a>
<a href="2026112/">2026112/</a>"#;

    #[test]
    fn the_dates_of_a_listing_come_the_latest_first() {
        assert_eq!(dates(&links(LISTING)), ["20261129", "20261122"]);
    }

    #[test]
    fn the_files_of_a_dump_are_those_of_its_date() {
        let files = r#"<a href="_SUCCESS">_SUCCESS</a>
<a href="jawikinews_content-20261129-00001.json.bz2">a</a>
<a href="jawikinews_content-20261129-00000.json.bz2">b</a>
<a href="jawikinews_content-20261122-00000.json.bz2">c</a>
<a href="jawikinews_general-20261129-00000.json.bz2">d</a>
<a href="jawikinews_content-20261129-00000.json.bz2.md5">e</a>"#;
        let links = links(files);
        assert!(links.contains(&"_SUCCESS"));
        assert_eq!(
            dump_files(&links, "20261129"),
            [
                "jawikinews_content-20261129-00000.json.bz2",
                "jawikinews_content-20261129-00001.json.bz2"
            ]
        );
    }

    #[test]
    fn the_resources_of_a_version_are_in_its_directory() {
        let (dictionary, model) = resource_paths("7.3.0", Path::new("/data"));
        assert_eq!(dictionary, Path::new("/data/lindera-7.3.0/lindera-ipadic"));
        assert_eq!(
            model,
            Path::new("/data/lindera-7.3.0/lindera-dependency-ipadic/dependency.model")
        );
    }

    #[test]
    fn the_version_of_lindera_names_the_archives_of_a_release() {
        let version = lindera::get_version();
        let parts: Vec<&str> = version.split('.').collect();
        assert_eq!(parts.len(), 3, "{version}");
        assert!(
            parts.iter().all(|part| part.parse::<u32>().is_ok()),
            "{version}"
        );
        assert!(is_name(version));
    }

    #[test]
    fn a_name_is_one_part_of_a_path() {
        for name in ["7.3.0", "ruri-v3-30m", "cl-nagoya", "main", "a_b"] {
            assert!(is_name(name), "{name}");
        }
        for name in ["", ".", "..", "a/b", "a b", "a?b", "é"] {
            assert!(!is_name(name), "{name}");
        }
    }

    #[test]
    fn refuses_a_model_that_is_not_a_name() {
        let directory = Path::new("/nowhere");
        for (model, revision) in [
            ("ruri", "main"),
            ("a/b/c", "main"),
            ("../b", "main"),
            ("a/b", ".."),
        ] {
            assert!(
                embedding_model(model, revision, directory, USER_AGENT).is_err(),
                "{model} {revision}"
            );
        }
    }

    #[test]
    fn the_date_of_a_dump_is_in_the_name_of_its_file() {
        assert_eq!(
            dump_date(Path::new(
                "/data/jawikinews_content-20261129-00000.json.bz2"
            )),
            "20261129"
        );
        assert_eq!(dump_date(Path::new("/data/articles.json")), "");
    }

    #[test]
    fn reads_the_articles_of_a_file_that_is_not_compressed() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("dump.json");
        fs::write(
            &path,
            "{\"index\": {\"_id\": 1}}\n{\"page_id\": 1, \"title\": \"題\", \"text\": \"本文\"}\n",
        )
        .unwrap();
        let articles = articles(&[path]).unwrap();
        assert_eq!(articles.len(), 1);
        assert_eq!(articles[0].title, "題");
    }
}
