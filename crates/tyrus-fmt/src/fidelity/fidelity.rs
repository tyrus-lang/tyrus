//! Whether a formatted text still is the program it was made from.

use tyrus_core::ast::Program;

use crate::comments::{Comment, extract_comments};

/// Whether `formatted` parses into `program` and keeps every comment.
pub(crate) fn is_same_program(program: &Program, comments: &[Comment], formatted: &str) -> bool {
    let Some(formatted_program) = crate::parse(formatted) else {
        return false;
    };
    shape(program) == shape(&formatted_program)
        && comment_texts(comments) == comment_texts(&extract_comments(formatted))
}

fn comment_texts(comments: &[Comment]) -> Vec<String> {
    let mut texts = comments
        .iter()
        .map(|comment| {
            comment
                .text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>();
    texts.sort_unstable();
    texts
}

/// The program with everything that only says where something was written left
/// out. The order of the exports has no meaning either: inline ones are printed
/// in place and the others at the end.
fn shape(program: &Program) -> String {
    let mut exports = program
        .exports
        .iter()
        .map(|export| without_positions(&format!("{export:?}")))
        .collect::<Vec<_>>();
    exports.sort_unstable();
    format!(
        "{}{}{}",
        without_positions(&format!("{:?}", program.imports)),
        exports.join(","),
        without_positions(&format!("{:?}", program.items))
    )
}

fn without_positions(written: &str) -> String {
    let shape = cut_each(written, "Span { start: ", |found| {
        found.find('}').map(|end| end + 1)
    });
    let shape = cut_each(&shape, "argument_ranges: [", |found| {
        found.find(']').map(|end| end + 1)
    });
    // The parser names a discarded binding after the position of its `_`.
    cut_each(&shape, "__tyrus_discard_", |found| {
        found.find(|character: char| !character.is_ascii_digit())
    })
}

/// Cuts each `marker` together with what follows it, up to where `end` says.
fn cut_each(text: &str, marker: &str, end: impl Fn(&str) -> Option<usize>) -> String {
    let mut pieces = text.split(marker);
    let mut kept = String::with_capacity(text.len());
    kept.push_str(pieces.next().unwrap_or_default());
    for piece in pieces {
        kept.push_str(&piece[end(piece).unwrap_or(piece.len())..]);
    }
    kept
}
