//! Analyzes a text with a `TextAnalyzer` of Tantivy, built of the tokenizer of Lindera with token
//! filters of Lindera, and a filter of Tantivy, and prints each token with its offsets and its
//! position, one per line.
//!
//! ```shell
//! cargo run --example tokenize --features embed-ipadic -- <dictionary> [<text>]
//! ```
//!
//! `<dictionary>` is `embedded://ipadic`, or the directory of a built Lindera dictionary, such
//! as lindera-ipadic, which needs no feature. The tags of the filter that drops tokens are those
//! of IPADIC.

// ANCHOR: example
use std::collections::HashSet;
use std::error::Error;

use lindera::analysis::token_filter::japanese_base_form::JapaneseBaseFormTokenFilter;
use lindera::analysis::token_filter::japanese_stop_tags::JapaneseStopTagsTokenFilter;
use lindera::dictionary::load_dictionary;
use lindera::mode::Mode;
use lindera::segmenter::Segmenter;
use lindera_tantivy::tokenizer::LinderaTokenizer;
use tantivy::tokenizer::{LowerCaser, TextAnalyzer, TokenStream};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let Some(dictionary) = args.next() else {
        eprintln!("usage: tokenize <dictionary> [<text>]");
        std::process::exit(2);
    };
    let text = args
        .next()
        .unwrap_or_else(|| "関西国際空港限定トートバッグ".to_string());

    // The tokenizer of Lindera
    let segmenter = Segmenter::new(Mode::Normal, load_dictionary(&dictionary)?, None);
    let mut tokenizer = LinderaTokenizer::from_segmenter(segmenter);

    // The token filters of Lindera, which read the details of a token in the dictionary: the first
    // turns a word into its base form, and the second drops the particles and the auxiliary verbs
    let stop_tags = HashSet::from(
        [
            "助詞,格助詞,一般",
            "助詞,係助詞",
            "助詞,接続助詞",
            "助詞,連体化",
            "助動詞",
        ]
        .map(String::from),
    );
    tokenizer
        .append_token_filter(JapaneseBaseFormTokenFilter::new().into())
        .append_token_filter(JapaneseStopTagsTokenFilter::new(stop_tags).into());

    // The analyzer of Tantivy: the tokenizer, and the filters of Tantivy after it
    let mut analyzer = TextAnalyzer::builder(tokenizer).filter(LowerCaser).build();

    let mut stream = analyzer.token_stream(&text);
    while stream.advance() {
        let token = stream.token();
        println!(
            "{}\t{}-{}\t{}",
            token.text, token.offset_from, token.offset_to, token.position
        );
    }

    Ok(())
}
// ANCHOR_END: example
