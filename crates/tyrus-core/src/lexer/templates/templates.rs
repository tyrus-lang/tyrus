//! Finds where a template literal and the interpolations inside it end.
//!
//! An interpolation holds code, and that code may hold strings, comments and
//! other templates, so the first backtick is not always the last one.

enum Open {
    /// The text of a template, up to its closing backtick.
    Text,
    /// The code of an interpolation, with the braces still open inside it.
    Code { braces: usize },
}

/// Where the backtick closing a template sits, given what follows the backtick
/// that opens it.
pub(super) fn template_end(source: &str) -> Option<usize> {
    closing_index(source.as_bytes(), 0, Open::Text)
}

/// Where the `}` closing an interpolation sits, given the position after its
/// `${`.
pub(crate) fn interpolation_end(source: &str, start: usize) -> Option<usize> {
    closing_index(source.as_bytes(), start, Open::Code { braces: 0 })
}

fn closing_index(bytes: &[u8], start: usize, outermost: Open) -> Option<usize> {
    let mut open = vec![outermost];
    let mut at = start;
    while at < bytes.len() {
        let next = bytes.get(at + 1).copied();
        match open.last_mut()? {
            Open::Text => match bytes[at] {
                b'\\' => at += 1,
                b'`' => {
                    open.pop();
                }
                b'$' if next == Some(b'{') => {
                    open.push(Open::Code { braces: 0 });
                    at += 1;
                }
                _ => {}
            },
            Open::Code { braces } => match bytes[at] {
                b'{' => *braces += 1,
                b'}' if *braces > 0 => *braces -= 1,
                b'}' => {
                    open.pop();
                }
                b'`' => open.push(Open::Text),
                b'/' if next == Some(b'/') => {
                    at += bytes[at..].iter().position(|byte| *byte == b'\n')?;
                }
                b'/' if next == Some(b'*') => {
                    at += 3 + bytes[at + 2..].windows(2).position(|pair| pair == b"*/")?;
                }
                // `don't` in the text of a JSX child is not a string.
                b'\'' if at > start && bytes[at - 1].is_ascii_alphanumeric() => {}
                quote @ (b'"' | b'\'') => {
                    at += 1;
                    while *bytes.get(at)? != quote {
                        at += if bytes[at] == b'\\' { 2 } else { 1 };
                    }
                }
                _ => {}
            },
        }
        if open.is_empty() {
            return Some(at);
        }
        at += 1;
    }
    None
}

/// Reads a whole template after its opening backtick. One that is not closed
/// as written ends at the next backtick, for the parser to report it.
pub(super) fn lex_template(lexer: &mut logos::Lexer<'_, super::Token>) -> Option<String> {
    let rest = lexer.remainder();
    let end = template_end(rest).or_else(|| first_backtick(rest))?;
    let content = rest[..end].to_string();
    lexer.bump(end + 1);
    Some(content)
}

fn first_backtick(source: &str) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'`' => return Some(at),
            b'\\' => at += 2,
            _ => at += 1,
        }
    }
    None
}
