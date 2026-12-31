//! Lindera tokenizer implementation for Tantivy.
//!
//! This module provides the [`LinderaTokenizer`] struct, which implements Tantivy's
//! [`Tokenizer`] trait using Lindera's morphological analysis capabilities.

use std::path::Path;

use tantivy::Result;
use tantivy::TantivyError;
use tantivy_tokenizer_api::{Token, Tokenizer};

use lindera::analysis::character_filter::BoxCharacterFilter;
use lindera::analysis::token_filter::BoxTokenFilter;
use lindera::analysis::tokenizer::{Tokenizer as LTokenizer, TokenizerBuilder};

use crate::stream::{LinderaTokenStream, give_joined_tokens_one_position};

/// A Tantivy tokenizer that uses Lindera for morphological analysis.
///
/// `LinderaTokenizer` wraps a Lindera tokenizer and provides an implementation of
/// Tantivy's `Tokenizer` trait. It can be configured in multiple ways:
///
/// - From a Lindera `Segmenter` (programmatic configuration)
/// - From a YAML configuration file
/// - From the `LINDERA_CONFIG_FILE` environment variable
///
/// The tokenizer supports character filters and token filters to customize the
/// tokenization process.
///
/// # Positions
///
/// The positions of the tokens are those that Lindera gives, but for a token that a filter
/// joined from others, as `japanese_compound_word` does: Lindera leaves it at all of their
/// positions, and here it has one, so that the next token is at the next position, where a
/// phrase query of Tantivy looks for it. A token that a filter dropped leaves its position
/// empty.
///
/// # Examples
///
/// ## Creating from a Segmenter
///
/// ```rust,ignore
/// use lindera::dictionary::load_dictionary;
/// use lindera::mode::Mode;
/// use lindera::segmenter::Segmenter;
/// use lindera_tantivy::tokenizer::LinderaTokenizer;
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let mode = Mode::Normal;
/// let dictionary = load_dictionary("embedded://ipadic")?;
/// let segmenter = Segmenter::new(mode, dictionary, None);
/// let tokenizer = LinderaTokenizer::from_segmenter(segmenter);
/// # Ok(())
/// # }
/// ```
///
/// ## Creating from a configuration file
///
/// ```rust,no_run
/// use std::path::Path;
/// use lindera_tantivy::tokenizer::LinderaTokenizer;
///
/// # fn main() -> tantivy::Result<()> {
/// let config_path = Path::new("lindera.yml");
/// let tokenizer = LinderaTokenizer::from_file(config_path)?;
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct LinderaTokenizer {
    tokenizer: LTokenizer,
    token: Token,
}

impl LinderaTokenizer {
    /// Creates a new `LinderaTokenizer` from the `LINDERA_CONFIG_FILE` environment variable.
    ///
    /// This method reads the path to a YAML configuration file from the `LINDERA_CONFIG_FILE`
    /// environment variable and constructs a tokenizer based on that configuration.
    ///
    /// When `LINDERA_CONFIG_FILE` is not set, Lindera reads the former name of the variable,
    /// `LINDERA_CONFIG_PATH`, and writes a deprecation warning to standard error. Lindera
    /// v8.0.0 will stop reading `LINDERA_CONFIG_PATH`.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Neither `LINDERA_CONFIG_FILE` nor `LINDERA_CONFIG_PATH` is set
    /// - The configuration file cannot be read or parsed
    /// - The configuration is invalid
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use lindera_tantivy::tokenizer::LinderaTokenizer;
    ///
    /// # fn main() -> tantivy::Result<()> {
    /// // Assumes LINDERA_CONFIG_FILE environment variable is set
    /// let tokenizer = LinderaTokenizer::new()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn new() -> Result<LinderaTokenizer> {
        let builder =
            TokenizerBuilder::new().map_err(|e| TantivyError::InvalidArgument(format!("{e:?}")))?;
        let tokenizer = builder
            .build()
            .map_err(|e| TantivyError::InvalidArgument(format!("{e:?}")))?;
        Ok(LinderaTokenizer {
            tokenizer,
            token: Default::default(),
        })
    }

    /// Creates a new `LinderaTokenizer` from a YAML configuration file.
    ///
    /// This method constructs a tokenizer by reading configuration from the specified
    /// YAML file path. The configuration file can specify the dictionary, mode,
    /// character filters, and token filters to use.
    ///
    /// # Arguments
    ///
    /// * `file_path` - Path to the YAML configuration file
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - The file cannot be read
    /// - The YAML is malformed
    /// - The configuration is invalid
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use std::path::Path;
    /// use lindera_tantivy::tokenizer::LinderaTokenizer;
    ///
    /// # fn main() -> tantivy::Result<()> {
    /// let config_path = Path::new("lindera.yml");
    /// let tokenizer = LinderaTokenizer::from_file(config_path)?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn from_file(file_path: &Path) -> Result<LinderaTokenizer> {
        let builder = TokenizerBuilder::from_file(file_path)
            .map_err(|e| TantivyError::InvalidArgument(format!("{e:?}")))?;
        let tokenizer = builder
            .build()
            .map_err(|e| TantivyError::InvalidArgument(format!("{e:?}")))?;
        Ok(LinderaTokenizer {
            tokenizer,
            token: Default::default(),
        })
    }

    /// Creates a new `LinderaTokenizer` from a Lindera `Segmenter`.
    ///
    /// This method provides direct programmatic control over the tokenizer configuration
    /// by accepting a pre-configured Lindera `Segmenter`. This is the most flexible way
    /// to create a tokenizer as it allows you to specify the exact dictionary, mode,
    /// and user dictionary to use.
    ///
    /// # Arguments
    ///
    /// * `segmenter` - A configured Lindera `Segmenter` instance
    ///
    /// # Examples
    ///
    /// ```rust,ignore
    /// use lindera::dictionary::load_dictionary;
    /// use lindera::mode::Mode;
    /// use lindera::segmenter::Segmenter;
    /// use lindera_tantivy::tokenizer::LinderaTokenizer;
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// // Create a segmenter with IPADIC dictionary in Normal mode
    /// let mode = Mode::Normal;
    /// let dictionary = load_dictionary("embedded://ipadic")?;
    /// let user_dictionary = None;
    /// let segmenter = Segmenter::new(mode, dictionary, user_dictionary);
    ///
    /// // Create the tokenizer
    /// let tokenizer = LinderaTokenizer::from_segmenter(segmenter);
    /// # Ok(())
    /// # }
    /// ```
    pub fn from_segmenter(segmenter: lindera::segmenter::Segmenter) -> LinderaTokenizer {
        LinderaTokenizer {
            tokenizer: LTokenizer::new(segmenter),
            token: Default::default(),
        }
    }

    /// Appends a character filter to the tokenizer.
    ///
    /// Character filters transform the input text before tokenization. They can be used
    /// for operations like Unicode normalization, mapping characters, or removing
    /// specific characters.
    ///
    /// Multiple character filters can be chained by calling this method multiple times.
    /// The filters will be applied in the order they were added.
    ///
    /// # Arguments
    ///
    /// * `character_filter` - The character filter to append
    ///
    /// # Returns
    ///
    /// Returns a mutable reference to self for method chaining.
    ///
    /// # Examples
    ///
    /// ```rust,ignore
    /// use lindera::analysis::character_filter::japanese_iteration_mark::JapaneseIterationMarkCharacterFilter;
    /// use lindera::dictionary::load_dictionary;
    /// use lindera::mode::Mode;
    /// use lindera::segmenter::Segmenter;
    /// use lindera_tantivy::tokenizer::LinderaTokenizer;
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let mode = Mode::Normal;
    /// let dictionary = load_dictionary("embedded://ipadic")?;
    /// let segmenter = Segmenter::new(mode, dictionary, None);
    /// let mut tokenizer = LinderaTokenizer::from_segmenter(segmenter);
    ///
    /// // Add a character filter
    /// let char_filter = JapaneseIterationMarkCharacterFilter::new(true, true);
    /// tokenizer.append_character_filter(char_filter.into());
    /// # Ok(())
    /// # }
    /// ```
    pub fn append_character_filter(&mut self, character_filter: BoxCharacterFilter) -> &mut Self {
        self.tokenizer.append_character_filter(character_filter);

        self
    }

    /// Appends a token filter to the tokenizer.
    ///
    /// Token filters transform the tokens after tokenization. They can be used for
    /// operations like lowercasing, removing stop words, or stemming.
    ///
    /// Multiple token filters can be chained by calling this method multiple times.
    /// The filters will be applied in the order they were added.
    ///
    /// # Arguments
    ///
    /// * `token_filter` - The token filter to append
    ///
    /// # Returns
    ///
    /// Returns a mutable reference to self for method chaining.
    ///
    /// # Examples
    ///
    /// ```rust,ignore
    /// use std::collections::HashSet;
    /// use lindera::analysis::token_filter::japanese_stop_tags::JapaneseStopTagsTokenFilter;
    /// use lindera::dictionary::load_dictionary;
    /// use lindera::mode::Mode;
    /// use lindera::segmenter::Segmenter;
    /// use lindera_tantivy::tokenizer::LinderaTokenizer;
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let mode = Mode::Normal;
    /// let dictionary = load_dictionary("embedded://ipadic")?;
    /// let segmenter = Segmenter::new(mode, dictionary, None);
    /// let mut tokenizer = LinderaTokenizer::from_segmenter(segmenter);
    ///
    /// // Add a token filter to remove specific part-of-speech tags
    /// let mut tags = HashSet::new();
    /// tags.insert("接続詞".to_string());
    /// let token_filter = JapaneseStopTagsTokenFilter::new(tags);
    /// tokenizer.append_token_filter(token_filter.into());
    /// # Ok(())
    /// # }
    /// ```
    pub fn append_token_filter(&mut self, token_filter: BoxTokenFilter) -> &mut Self {
        self.tokenizer.token_filters.push(token_filter);

        self
    }
}

impl Tokenizer for LinderaTokenizer {
    type TokenStream<'a> = LinderaTokenStream<'a>;

    /// Tokenizes `text` with Lindera, with the character filters and the token
    /// filters of the tokenizer.
    ///
    /// # Panics
    ///
    /// Panics when Lindera returns an error for `text`, since a Tantivy tokenizer
    /// cannot return one. The token filter `japanese_dependency_pair` without
    /// `japanese_dependency` before it is such a case: it returns an error for a
    /// text that has a token. In an index, the thread that indexes the document
    /// panics, `IndexWriter::add_document` has returned `Ok`, and
    /// `IndexWriter::commit` returns an error.
    #[inline]
    fn token_stream<'a>(&'a mut self, text: &'a str) -> LinderaTokenStream<'a> {
        self.token.reset();
        let mut tokens = self.tokenizer.tokenize(text).unwrap();
        give_joined_tokens_one_position(&mut tokens);
        LinderaTokenStream {
            tokens,
            token: &mut self.token,
            current_index: 0,
        }
    }
}

#[cfg(test)]
#[cfg(any(
    feature = "embed-ipadic",
    feature = "embed-unidic",
    feature = "embed-unidic-cwj",
    feature = "embed-unidic-csj",
    feature = "embed-sudachidict",
    feature = "embed-jumandic",
    feature = "embed-ko-dic",
    feature = "embed-cc-cedict",
    feature = "embed-jieba"
))]
mod tests {
    use lindera::segmenter::Segmenter;
    use tantivy_tokenizer_api::{Token, TokenStream, Tokenizer};

    use lindera::dictionary::load_dictionary;
    use lindera::mode::Mode;

    use super::LinderaTokenizer;

    fn token_stream_helper(text: &str, dictionary_uri: &str) -> Vec<Token> {
        let mode = Mode::Normal;
        let dictionary = load_dictionary(dictionary_uri).unwrap();
        let user_dictionary = None;
        let segmenter = Segmenter::new(mode, dictionary, user_dictionary);
        let mut tokenizer = LinderaTokenizer::from_segmenter(segmenter);

        collect_tokens(&mut tokenizer, text)
    }

    /// Collects the Tantivy tokens that `tokenizer` produces for `text`.
    fn collect_tokens(tokenizer: &mut LinderaTokenizer, text: &str) -> Vec<Token> {
        let mut token_stream = tokenizer.token_stream(text);
        let mut tokens: Vec<Token> = vec![];
        let mut add_token = |token: &Token| {
            tokens.push(token.clone());
        };
        token_stream.process(&mut add_token);

        tokens
    }

    #[cfg(feature = "embed-ipadic")]
    fn token_stream_helper_ipadic(text: &str) -> Vec<Token> {
        token_stream_helper(text, "embedded://ipadic")
    }

    #[cfg(feature = "embed-unidic")]
    fn token_stream_helper_unidic(text: &str) -> Vec<Token> {
        token_stream_helper(text, "embedded://unidic")
    }

    #[cfg(feature = "embed-unidic-cwj")]
    fn token_stream_helper_unidic_cwj(text: &str) -> Vec<Token> {
        token_stream_helper(text, "embedded://unidic-cwj")
    }

    #[cfg(feature = "embed-unidic-csj")]
    fn token_stream_helper_unidic_csj(text: &str) -> Vec<Token> {
        token_stream_helper(text, "embedded://unidic-csj")
    }

    #[cfg(feature = "embed-sudachidict")]
    fn token_stream_helper_sudachidict(text: &str) -> Vec<Token> {
        token_stream_helper(text, "embedded://sudachidict")
    }

    #[cfg(feature = "embed-jumandic")]
    fn token_stream_helper_jumandic(text: &str) -> Vec<Token> {
        token_stream_helper(text, "embedded://jumandic")
    }

    #[cfg(feature = "embed-ko-dic")]
    fn token_stream_helper_kodic(text: &str) -> Vec<Token> {
        token_stream_helper(text, "embedded://ko-dic")
    }

    #[cfg(feature = "embed-cc-cedict")]
    fn token_stream_helper_cccedict(text: &str) -> Vec<Token> {
        token_stream_helper(text, "embedded://cc-cedict")
    }

    #[cfg(feature = "embed-jieba")]
    fn token_stream_helper_jieba(text: &str) -> Vec<Token> {
        token_stream_helper(text, "embedded://jieba")
    }

    /// This is a function that can be used in tests and doc tests
    /// to assert a token's correctness.
    pub fn assert_token(token: &Token, position: usize, text: &str, from: usize, to: usize) {
        assert_eq!(
            token.position, position,
            "expected position {position} but {token:?}"
        );
        assert_eq!(token.text, text, "expected text {text} but {token:?}");
        assert_eq!(
            token.offset_from, from,
            "expected offset_from {from} but {token:?}"
        );
        assert_eq!(token.offset_to, to, "expected offset_to {to} but {token:?}");
    }

    #[test]
    #[cfg(feature = "embed-ipadic")]
    fn test_tokenize_ipadic() {
        let tokens = token_stream_helper_ipadic("羽田空港限定トートバッグ");
        assert_eq!(tokens.len(), 3);
        assert_token(&tokens[0], 0, "羽田空港", 0, 12);
        assert_token(&tokens[1], 1, "限定", 12, 18);
        assert_token(&tokens[2], 2, "トートバッグ", 18, 36);
    }

    #[test]
    #[cfg(feature = "embed-unidic")]
    fn test_tokenize_unidic() {
        let tokens = token_stream_helper_unidic("羽田空港限定トートバッグ");
        assert_eq!(tokens.len(), 5);
        assert_token(&tokens[0], 0, "羽田", 0, 6);
        assert_token(&tokens[1], 1, "空港", 6, 12);
        assert_token(&tokens[2], 2, "限定", 12, 18);
        assert_token(&tokens[3], 3, "トート", 18, 27);
        assert_token(&tokens[4], 4, "バッグ", 27, 36);
    }

    #[test]
    #[cfg(feature = "embed-unidic-cwj")]
    fn test_tokenize_unidic_cwj() {
        let tokens = token_stream_helper_unidic_cwj("羽田空港限定トートバッグ");
        assert_eq!(tokens.len(), 5);
        assert_token(&tokens[0], 0, "羽田", 0, 6);
        assert_token(&tokens[1], 1, "空港", 6, 12);
        assert_token(&tokens[2], 2, "限定", 12, 18);
        assert_token(&tokens[3], 3, "トート", 18, 27);
        assert_token(&tokens[4], 4, "バッグ", 27, 36);
    }

    #[test]
    #[cfg(feature = "embed-unidic-csj")]
    fn test_tokenize_unidic_csj() {
        let tokens = token_stream_helper_unidic_csj("羽田空港限定トートバッグ");
        assert_eq!(tokens.len(), 5);
        assert_token(&tokens[0], 0, "羽田", 0, 6);
        assert_token(&tokens[1], 1, "空港", 6, 12);
        assert_token(&tokens[2], 2, "限定", 12, 18);
        assert_token(&tokens[3], 3, "トート", 18, 27);
        assert_token(&tokens[4], 4, "バッグ", 27, 36);
    }

    #[test]
    #[cfg(feature = "embed-sudachidict")]
    fn test_tokenize_sudachidict() {
        let tokens = token_stream_helper_sudachidict("羽田空港限定トートバッグ");
        assert_eq!(tokens.len(), 3);
        assert_token(&tokens[0], 0, "羽田空港", 0, 12);
        assert_token(&tokens[1], 1, "限定", 12, 18);
        assert_token(&tokens[2], 2, "トートバッグ", 18, 36);
    }

    #[test]
    #[cfg(feature = "embed-jumandic")]
    fn test_tokenize_jumandic() {
        let tokens = token_stream_helper_jumandic("羽田空港限定トートバッグ");
        assert_eq!(tokens.len(), 4);
        assert_token(&tokens[0], 0, "羽田", 0, 6);
        assert_token(&tokens[1], 1, "空港", 6, 12);
        assert_token(&tokens[2], 2, "限定", 12, 18);
        assert_token(&tokens[3], 3, "トートバッグ", 18, 36);
    }

    #[test]
    #[cfg(feature = "embed-ko-dic")]
    fn test_tokenize_kodic() {
        let tokens = token_stream_helper_kodic("하네다공항한정토트백");
        assert_eq!(tokens.len(), 4);
        assert_token(&tokens[0], 0, "하네다", 0, 9);
        assert_token(&tokens[1], 1, "공항", 9, 15);
        assert_token(&tokens[2], 2, "한정", 15, 21);
        assert_token(&tokens[3], 3, "토트백", 21, 30);
    }

    #[test]
    #[cfg(feature = "embed-cc-cedict")]
    fn test_tokenize_cccedict() {
        let tokens = token_stream_helper_cccedict("羽田机场限量版手提包");
        assert_eq!(tokens.len(), 6);
        assert_token(&tokens[0], 0, "羽田", 0, 6);
        assert_token(&tokens[1], 1, "机场", 6, 12);
        assert_token(&tokens[2], 2, "限", 12, 15);
        assert_token(&tokens[3], 3, "量", 15, 18);
        assert_token(&tokens[4], 4, "版", 18, 21);
        assert_token(&tokens[5], 5, "手提包", 21, 30);
    }

    #[test]
    #[cfg(feature = "embed-jieba")]
    fn test_tokenize_jieba() {
        let tokens = token_stream_helper_jieba("羽田机场限量版手提包");
        assert_eq!(tokens.len(), 6);
        assert_token(&tokens[0], 0, "羽田", 0, 6);
        assert_token(&tokens[1], 1, "机场", 6, 12);
        assert_token(&tokens[2], 2, "限量", 12, 18);
        assert_token(&tokens[3], 3, "版", 18, 21);
        assert_token(&tokens[4], 4, "手提", 21, 27);
        assert_token(&tokens[5], 5, "包", 27, 30);
    }

    /// Tests of the token filter `japanese_dependency`, with the models that the
    /// `embed-dependency-*` features embed.
    #[cfg(any(
        all(feature = "embed-ipadic", feature = "embed-dependency-ipadic"),
        all(feature = "embed-unidic", feature = "embed-dependency-unidic"),
        all(feature = "embed-unidic-cwj", feature = "embed-dependency-unidic-cwj"),
        all(feature = "embed-unidic-csj", feature = "embed-dependency-unidic-csj")
    ))]
    mod dependency {
        use lindera::analysis::token_filter::BoxTokenFilter;
        use lindera::analysis::token_filter::japanese_dependency::JapaneseDependencyTokenFilter;
        use lindera::dictionary::load_dictionary;
        use lindera::mode::Mode;
        use lindera::segmenter::Segmenter;

        use super::super::LinderaTokenizer;
        use super::{collect_tokens, token_stream_helper};

        /// The sentence of the tests, the example of the Lindera documentation.
        const TEXT: &str = "彼は赤い花を見た。";

        /// Builds a tokenizer of the embedded dictionary `dictionary` (such as `ipadic`)
        /// with the token filter `japanese_dependency` and the model embedded for it.
        fn tokenizer_with_dependency(dictionary: &str) -> LinderaTokenizer {
            let dictionary_uri = format!("embedded://{dictionary}");
            let segmenter = Segmenter::new(
                Mode::Normal,
                load_dictionary(&dictionary_uri).unwrap(),
                None,
            );
            let mut tokenizer = LinderaTokenizer::from_segmenter(segmenter);
            let filter = JapaneseDependencyTokenFilter::from_embedded(dictionary).unwrap();
            tokenizer.append_token_filter(BoxTokenFilter::from(filter));
            tokenizer
        }

        /// Asserts that `tokenizer` analyzes the dependencies of [`TEXT`], and that it
        /// gives the same Tantivy tokens as a tokenizer of `dictionary_uri` without
        /// token filters.
        ///
        /// The filter writes its result on the Lindera tokens only, and a Tantivy token
        /// has no field for it, so the tokens that are indexed do not change. Without the
        /// check that every Lindera token has the result, the comparison would also pass
        /// if the filter did not run.
        fn assert_dependency_keeps_tokens(tokenizer: &mut LinderaTokenizer, dictionary_uri: &str) {
            {
                let lindera_tokens = tokenizer.tokenizer.tokenize(TEXT).unwrap();
                assert!(!lindera_tokens.is_empty(), "no token with {dictionary_uri}");
                assert!(
                    lindera_tokens
                        .iter()
                        .all(|token| token.dependency().is_some()),
                    "every token should have the result of the dependency analysis with {dictionary_uri}"
                );
            }

            assert_eq!(
                collect_tokens(tokenizer, TEXT),
                token_stream_helper(TEXT, dictionary_uri)
            );
        }

        #[test]
        #[cfg(all(feature = "embed-ipadic", feature = "embed-dependency-ipadic"))]
        fn test_dependency_ipadic() {
            let mut tokenizer = tokenizer_with_dependency("ipadic");
            assert_dependency_keeps_tokens(&mut tokenizer, "embedded://ipadic");
        }

        #[test]
        #[cfg(all(feature = "embed-unidic", feature = "embed-dependency-unidic"))]
        fn test_dependency_unidic() {
            let mut tokenizer = tokenizer_with_dependency("unidic");
            assert_dependency_keeps_tokens(&mut tokenizer, "embedded://unidic");
        }

        #[test]
        #[cfg(all(feature = "embed-unidic-cwj", feature = "embed-dependency-unidic-cwj"))]
        fn test_dependency_unidic_cwj() {
            let mut tokenizer = tokenizer_with_dependency("unidic-cwj");
            assert_dependency_keeps_tokens(&mut tokenizer, "embedded://unidic-cwj");
        }

        #[test]
        #[cfg(all(feature = "embed-unidic-csj", feature = "embed-dependency-unidic-csj"))]
        fn test_dependency_unidic_csj() {
            let mut tokenizer = tokenizer_with_dependency("unidic-csj");
            assert_dependency_keeps_tokens(&mut tokenizer, "embedded://unidic-csj");
        }

        /// A Lindera configuration file that names the token filter loads, with the
        /// model given as `embedded://ipadic`.
        #[test]
        #[cfg(all(feature = "embed-ipadic", feature = "embed-dependency-ipadic"))]
        fn test_dependency_from_file() {
            let config_file = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests")
                .join("fixtures")
                .join("japanese_dependency.yml");
            let mut tokenizer = LinderaTokenizer::from_file(&config_file)
                .expect("from_file should load a configuration that names japanese_dependency");
            assert_dependency_keeps_tokens(&mut tokenizer, "embedded://ipadic");
        }
    }
}
