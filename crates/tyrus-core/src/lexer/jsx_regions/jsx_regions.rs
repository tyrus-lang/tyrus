//! Finds the text between JSX tags while the source is being lexed. That text
//! belongs to the page, not to the program, so it must not be read as tokens:
//! an apostrophe opens no string there, and `//` starts no comment.

use super::Token;
use std::ops::Range;

enum Region {
    /// Between the `<` of a tag and its `>`.
    Tag {
        closing: bool,
        self_closing: bool,
        type_arguments: usize,
    },
    /// Between an opening tag and its closing one.
    Children,
    /// Between the braces of `{expression}`.
    Expression { braces: usize },
}

#[derive(Default)]
pub(super) struct JsxRegions {
    open: Vec<Region>,
}

/// What the lexer has to do after a token.
pub(super) enum Next {
    Continue,
    /// The token was the `>` of a tag, whatever was lexed with it.
    EndTag,
    /// Text starts right after the token.
    Text,
}

impl JsxRegions {
    /// Follows `token`, about to be pushed after `tokens`.
    pub(super) fn follow(
        &mut self,
        source: &str,
        tokens: &[(Token, Range<usize>)],
        token: &Token,
        range: &Range<usize>,
    ) -> Next {
        match self.open.last_mut() {
            Some(Region::Tag {
                closing,
                self_closing,
                type_arguments,
            }) => match token {
                Token::LBrace => {
                    self.open.push(Region::Expression { braces: 1 });
                    Next::Continue
                }
                Token::Lt => {
                    *type_arguments += 1;
                    Next::Continue
                }
                Token::Gt if *type_arguments > 0 => {
                    *type_arguments -= 1;
                    Next::Continue
                }
                Token::Slash => {
                    *self_closing = source[range.end..].starts_with('>');
                    Next::Continue
                }
                Token::Gt
                | Token::Gte
                | Token::Shr
                | Token::UShr
                | Token::ShrEq
                | Token::UShrEq => {
                    let (closing, self_closing) = (*closing, *self_closing);
                    self.open.pop();
                    if closing {
                        self.open.pop();
                    } else if !self_closing {
                        self.open.push(Region::Children);
                    }
                    Next::EndTag
                }
                _ => Next::Continue,
            },
            Some(Region::Expression { braces }) => {
                match token {
                    Token::LBrace => *braces += 1,
                    Token::RBrace => {
                        *braces -= 1;
                        if *braces == 0 {
                            self.open.pop();
                            return self.text_or_continue();
                        }
                    }
                    Token::Lt if opens_element(source, tokens, range.start) => self.open_tag(false),
                    _ => {}
                }
                Next::Continue
            }
            Some(Region::Children) => {
                match token {
                    Token::Lt => self.open_tag(source[range.end..].starts_with('/')),
                    Token::LBrace => self.open.push(Region::Expression { braces: 1 }),
                    // The text stopped at something that opens neither.
                    _ => self.open.clear(),
                }
                Next::Continue
            }
            None => {
                if matches!(token, Token::Lt) && opens_element(source, tokens, range.start) {
                    self.open_tag(false);
                }
                Next::Continue
            }
        }
    }

    /// What follows the end of a tag or of an `{expression}`.
    pub(super) fn text_or_continue(&self) -> Next {
        match self.open.last() {
            Some(Region::Children) => Next::Text,
            _ => Next::Continue,
        }
    }

    fn open_tag(&mut self, closing: bool) {
        self.open.push(Region::Tag {
            closing,
            self_closing: false,
            type_arguments: 0,
        });
    }
}

/// Where the text starting at `start` ends.
pub(super) fn text_end(source: &str, start: usize) -> usize {
    source[start..]
        .find(['<', '{'])
        .map_or(source.len(), |length| start + length)
}

/// Whether the `<` at `start` opens an element, and not a comparison or the type
/// parameters of a function.
fn opens_element(source: &str, tokens: &[(Token, Range<usize>)], start: usize) -> bool {
    if !starts_an_operand(tokens) {
        return false;
    }
    let rest = &source[start + 1..];
    if rest.starts_with('>') {
        return true;
    }
    let name_length = rest
        .find(|character: char| {
            !(character.is_alphanumeric() || matches!(character, '_' | '$' | '.' | '-' | ':'))
        })
        .unwrap_or(rest.len());
    let name = &rest[..name_length];
    if !name.starts_with(|character: char| character.is_alphabetic() || character == '_') {
        return false;
    }
    let after = &rest[name_length..];
    match after.chars().next() {
        // `<T>(value: T) => ...` and `<p>(text)</p>` start the same way.
        Some('>') => after.contains(&format!("</{name}")),
        Some('/') => true,
        Some('<') => true,
        Some(character) if character.is_whitespace() => {
            // What follows is an attribute or the end of the tag.
            let word = after.trim_start();
            let is_bound = word
                .strip_prefix("extends")
                .is_some_and(|rest| rest.starts_with(char::is_whitespace));
            !is_bound
                && (word.starts_with(|character: char| {
                    character.is_alphabetic() || matches!(character, '_' | '{' | '>')
                }) || word.starts_with("/>"))
        }
        _ => false,
    }
}

/// Whether the token after `tokens` starts an operand instead of following one.
fn starts_an_operand(tokens: &[(Token, Range<usize>)]) -> bool {
    if super::can_start_regex_literal(tokens) {
        return true;
    }
    match tokens {
        // `++<b/>` against `index++ < limit`.
        [before @ .., (Token::PlusPlus | Token::MinusMinus, _)] => starts_an_operand(before),
        [.., (last, _)] => matches!(
            last,
            Token::Lt
                | Token::Lte
                | Token::Gt
                | Token::Gte
                | Token::Shl
                | Token::Shr
                | Token::UShr
                | Token::Power
                | Token::DotDot
                | Token::DotDotEq
        ),
        [] => true,
    }
}
