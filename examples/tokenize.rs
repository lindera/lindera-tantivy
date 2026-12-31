//! Analyzes a text with a `TextAnalyzer` of Tantivy, built of the tokenizer of Lindera and a
//! filter of Tantivy, and prints each token with its offsets and its position, one per line.
//!
//! ```shell
//! cargo run --example tokenize --features embed-ipadic -- <dictionary> [<text>]
//! ```
//!
//! `<dictionary>` is `embedded://ipadic`, or the directory of a built Lindera dictionary, such
//! as lindera-ipadic, which needs no feature.

// ANCHOR: example
use std::error::Error;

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
    let tokenizer = LinderaTokenizer::from_segmenter(segmenter);

    // The analyzer of Tantivy: the tokenizer, and the filters after it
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
