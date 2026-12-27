//! Token stream implementation for Lindera tokenizer.
//!
//! This module provides the [`LinderaTokenStream`] struct, which implements Tantivy's
//! [`TokenStream`] trait to iterate over tokens produced by Lindera's morphological analysis.

use tantivy_tokenizer_api::{Token, TokenStream};

use lindera::token::Token as LToken;

/// A token stream that iterates over tokens produced by Lindera.
///
/// `LinderaTokenStream` is created by [`LinderaTokenizer`](crate::tokenizer::LinderaTokenizer)
/// and provides access to the tokens produced by Lindera's morphological analysis.
/// It implements Tantivy's `TokenStream` trait, allowing it to be used in Tantivy's
/// indexing and search pipeline.
///
/// Each token contains information about:
/// - The surface form (text)
/// - Byte offsets in the original text
/// - Position in the token sequence
/// - Position length, which is more than 1 for a compound that comes with its fragments
///
/// A token that a filter joined from others has one position:
/// [`LinderaTokenizer`](crate::tokenizer::LinderaTokenizer) describes the positions.
///
/// # Note
///
/// This struct is typically not created directly by users. Instead, it's created
/// internally by `LinderaTokenizer::token_stream()`.
pub struct LinderaTokenStream<'a> {
    pub tokens: Vec<LToken<'a>>,
    pub token: &'a mut Token,
    pub current_index: usize,
}

impl<'a> TokenStream for LinderaTokenStream<'a> {
    /// Advances to the next token in the stream.
    ///
    /// This method moves the stream forward to the next token and updates the current
    /// token with its surface form, byte offsets, and position information.
    ///
    /// # Returns
    ///
    /// Returns `true` if there was a next token, `false` if the end of the stream
    /// has been reached.
    fn advance(&mut self) -> bool {
        if self.current_index >= self.tokens.len() {
            return false;
        }

        let token = &self.tokens[self.current_index];
        self.token.text = token.surface.to_string();
        self.token.offset_from = token.byte_start;
        self.token.offset_to = token.byte_end;
        self.token.position = token.position;
        self.token.position_length = token.position_length;

        self.current_index += 1;
        true
    }

    /// Returns a reference to the current token.
    ///
    /// # Returns
    ///
    /// An immutable reference to the current token.
    #[inline(always)]
    fn token(&self) -> &Token {
        self.token
    }

    /// Returns a mutable reference to the current token.
    ///
    /// # Returns
    ///
    /// A mutable reference to the current token, allowing for modifications
    /// such as lowercasing or stemming.
    #[inline(always)]
    fn token_mut(&mut self) -> &mut Token {
        self.token
    }
}

/// Gives one position to each token that a filter joined from others.
///
/// Lindera leaves a joined token at the positions of the tokens that it was made of:
/// `japanese_compound_word` makes of 三十五本 the token 三十五 at the position 0 with the
/// length 3, and 本 stays at 3. A query of Tantivy compares the positions and never reads
/// the lengths, so a phrase would find 本 at another distance from 三十五 than from 35.
///
/// A token is joined when it is longer than 1 and the next token starts after the
/// positions that it covers. The positions that it covers after its first one are
/// removed, and the tokens after it move down. The other positions stay:
///
/// - The gap of a token that a filter dropped, which no token covers.
/// - Those of a compound that comes with its fragments, which the mode `mixed` of
///   `korean_decompound` makes. The first fragment left starts at a position of the
///   compound, even when a filter dropped another one. When a filter dropped all of
///   them, the positions do not tell the compound from a joined token, and it gets one
///   position as well.
///
/// # Arguments
///
/// * `tokens` - The tokens of a text, in the order of their positions.
pub(crate) fn give_joined_tokens_one_position(tokens: &mut [LToken<'_>]) {
    // In increasing order, since a joined token ends before the next token starts.
    let mut removed = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if token.position_length <= 1 {
            continue;
        }
        let end = token.position + token.position_length;
        let next = tokens.get(index + 1);
        if next.is_none_or(|next| next.position >= end) {
            removed.extend(token.position + 1..end);
        }
    }
    if removed.is_empty() {
        return;
    }

    let new_position =
        |position: usize| position - removed.partition_point(|&other| other < position);
    for token in tokens {
        let end = new_position(token.position + token.position_length);
        token.position = new_position(token.position);
        token.position_length = end - token.position;
    }
}

#[cfg(test)]
#[cfg(feature = "embed-ipadic")]
mod tests {
    use lindera::analysis::tokenizer::Tokenizer;
    use lindera::dictionary::load_dictionary;
    use lindera::mode::Mode;
    use lindera::segmenter::Segmenter;

    use super::give_joined_tokens_one_position;

    /// Runs [`give_joined_tokens_one_position`] on tokens at the positions and with the
    /// lengths of `before`, and returns the positions and the lengths after it.
    fn after(before: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let dictionary = load_dictionary("embedded://ipadic").unwrap();
        let tokenizer = Tokenizer::new(Segmenter::new(Mode::Normal, dictionary, None));
        let token = tokenizer.tokenize("本").unwrap().remove(0);

        let mut tokens: Vec<_> = before
            .iter()
            .map(|&(position, position_length)| {
                let mut token = token.clone();
                token.position = position;
                token.position_length = position_length;
                token
            })
            .collect();
        give_joined_tokens_one_position(&mut tokens);
        tokens
            .iter()
            .map(|token| (token.position, token.position_length))
            .collect()
    }

    #[test]
    fn test_joined_token_has_one_position() {
        // Two joined tokens: the second one moves too, and is the last token.
        assert_eq!(
            after(&[(0, 1), (1, 3), (4, 1), (5, 2)]),
            [(0, 1), (1, 1), (2, 1), (3, 1)]
        );
    }

    #[test]
    fn test_gap_of_dropped_token_stays() {
        // No token at 1, before the joined one, nor at 5, after it.
        assert_eq!(after(&[(0, 1), (2, 3), (6, 1)]), [(0, 1), (2, 1), (4, 1)]);
    }

    #[test]
    fn test_compound_with_its_fragments_keeps_its_length() {
        // A joined token, a compound with its three fragments, and a token.
        assert_eq!(
            after(&[(0, 2), (2, 3), (2, 1), (3, 1), (4, 1), (5, 1)]),
            [(0, 1), (1, 3), (1, 1), (2, 1), (3, 1), (4, 1)]
        );
    }

    #[test]
    fn test_gap_of_dropped_fragment_stays() {
        // Two compounds of two fragments: the second fragment of the first one is
        // dropped, and the first fragment of the second one.
        let positions = [(0, 2), (0, 1), (2, 2), (3, 1), (4, 1)];
        assert_eq!(after(&positions), positions);
    }

    #[test]
    fn test_joined_fragments_have_one_position() {
        // Two compounds of three fragments: the first two of the first one are joined,
        // and the last two of the second one. The compounds are shorter for it.
        assert_eq!(
            after(&[(0, 3), (0, 2), (2, 1), (3, 3), (3, 1), (4, 2), (6, 1)]),
            [(0, 2), (0, 1), (1, 1), (2, 2), (2, 1), (3, 1), (4, 1)]
        );
    }
}
