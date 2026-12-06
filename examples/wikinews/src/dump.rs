//! Reads the articles out of a dump of the search index of Wikinews.

use serde_json::Value;

use crate::{Article, Result};

/// `text` without control characters, each one made a space.
///
/// The control characters are those below U+0020, among them the tab and the line feed, and
/// U+007F. A page shows none of them, and a text without them is one line, which a snippet can
/// be cut out of anywhere.
pub fn clean(text: &str) -> String {
    text.chars()
        .map(|character| {
            if (character as u32) < 0x20 || character as u32 == 0x7F {
                ' '
            } else {
                character
            }
        })
        .collect()
}

/// The articles of a dump of the search index of Wikinews, from its lines.
///
/// The dump has the format of the bulk API of Elasticsearch: a line with an action, then a
/// line with the document of a page, each a JSON object:
///
/// ```text
/// {"index": {"_id": 28809}}
/// {"page_id": 28809, "namespace": 0, "title": "...", "text": "...", "category": [...], ...}
/// ```
///
/// A page without text, which a redirect is, and a page outside the namespace of the articles
/// give nothing.
///
/// The result is an iterator: it hands out one article at a time, so a caller can read a large
/// dump without keeping all of it in memory. An item is an error when a line is not JSON, or
/// when a page has no `page_id`.
pub fn read_dump<I, S>(lines: I) -> impl Iterator<Item = Result<Article>>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    lines.into_iter().filter_map(|line| {
        let line = line.as_ref().trim();
        if line.is_empty() {
            return None;
        }
        // `transpose` turns the `Result<Option<Article>>` of a line into the
        // `Option<Result<Article>>` that `filter_map` wants: nothing for a line without an
        // article, an article, or an error.
        article(line).transpose()
    })
}

/// The article of one line of a dump, or `None` for a line that has none.
fn article(line: &str) -> Result<Option<Article>> {
    let page: Value = serde_json::from_str(line)?;
    // A line with an action has `index` and nothing of a page.
    if page.get("index").is_some() && page.get("title").is_none() {
        return Ok(None);
    }
    let string = |name: &str| page.get(name).and_then(Value::as_str).unwrap_or_default();
    let text = clean(string("text")).trim().to_string();
    // The namespace 0 has the articles; the others have the pages of users, of help, and so on.
    let namespace = page.get("namespace").and_then(Value::as_i64).unwrap_or(0);
    if text.is_empty() || namespace != 0 {
        return Ok(None);
    }
    let id = page
        .get("page_id")
        .and_then(Value::as_u64)
        .ok_or("a page of the dump has no page_id")?;
    let categories = page
        .get("category")
        .and_then(Value::as_array)
        .map(|categories| {
            categories
                .iter()
                .filter_map(Value::as_str)
                .map(clean)
                .collect()
        })
        .unwrap_or_default();
    Ok(Some(Article {
        id,
        title: clean(string("title")),
        text,
        categories,
        created: string("create_timestamp").to_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_articles_and_skips_the_rest() {
        let lines = [
            r#"{"index": {"_id": 1}}"#,
            "{\"page_id\": 1, \"namespace\": 0, \"title\": \"記事\", \"text\": \"本文\\u0002です。\", \"category\": [\"日本\"], \"create_timestamp\": \"2024-01-01T00:00:00Z\"}",
            r#"{"index": {"_id": 2}}"#,
            r#"{"page_id": 2, "namespace": 0, "title": "転送", "text": ""}"#,
            r#"{"index": {"_id": 3}}"#,
            r#"{"page_id": 3, "namespace": 4, "title": "方針", "text": "方針の本文"}"#,
            "",
        ];
        let articles: Vec<Article> = read_dump(lines).collect::<Result<_>>().unwrap();
        assert_eq!(
            articles,
            vec![Article {
                id: 1,
                title: "記事".to_string(),
                text: "本文 です。".to_string(),
                categories: vec!["日本".to_string()],
                created: "2024-01-01T00:00:00Z".to_string(),
            }]
        );
    }

    #[test]
    fn a_line_that_is_not_json_is_an_error() {
        let articles: Result<Vec<Article>> = read_dump(["{"]).collect();
        assert!(articles.is_err());
    }
}
