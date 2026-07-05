//! Workspace automation. Generates per-editor artifacts from the compiler
//! lexicon (`rsts_core::keywords`) so the reserved-keyword list lives in exactly
//! one place. Adding an editor (Zed, Neovim, ...) means adding a target here.
//!
//! Usage:
//!   cargo run -p xtask            # write generated artifacts
//!   cargo run -p xtask -- --check # verify; exit non-zero if any drifted

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

/// The TextMate grammar consumed by the VS Code extension.
fn grammar_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../editors/vscode/syntaxes/rsts.tmLanguage.json")
}

/// The `match` regex (as it appears inside the JSON string) for the reserved
/// future keywords, built from the single source `RESERVED_FUTURE`. The `(?<!\.)`
/// skips member access (`obj.get`); `\b` bounds whole words. The doubled
/// backslashes are the JSON escaping of `\.` and `\b`.
fn reserved_keyword_match() -> String {
    let alternation = rsts_core::keywords::RESERVED_FUTURE.join("|");
    format!(r"(?<!\\.)\\b(?:{alternation})\\b")
}

/// Replaces the `match` of the `keyword.other.reserved.rsts` pattern in the
/// grammar with the generated regex, leaving the rest of the file byte-for-byte
/// unchanged.
fn render_grammar(content: &str) -> Result<String, String> {
    let anchor = r#""name": "keyword.other.reserved.rsts", "match": ""#;
    let anchor_pos = content
        .find(anchor)
        .ok_or("reserved keyword pattern not found in the grammar")?;
    let match_start = anchor_pos + anchor.len();
    let match_len = content[match_start..]
        .find('"')
        .ok_or("unterminated `match` string in the grammar")?;
    let match_end = match_start + match_len;
    Ok(format!(
        "{}{}{}",
        &content[..match_start],
        reserved_keyword_match(),
        &content[match_end..]
    ))
}

/// A generated artifact: its path and desired content.
fn artifacts() -> Result<Vec<(PathBuf, String)>, String> {
    let grammar = grammar_path();
    let content = fs::read_to_string(&grammar)
        .map_err(|error| format!("could not read {}: {error}", grammar.display()))?;
    Ok(vec![(grammar, render_grammar(&content)?)])
}

fn main() -> ExitCode {
    let check = std::env::args().any(|arg| arg == "--check");
    let artifacts = match artifacts() {
        Ok(artifacts) => artifacts,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };

    let mut drifted = false;
    for (path, desired) in artifacts {
        let current = fs::read_to_string(&path).unwrap_or_default();
        if current == desired {
            continue;
        }
        drifted = true;
        if check {
            eprintln!("out of date: {}", path.display());
        } else if let Err(error) = fs::write(&path, &desired) {
            eprintln!("error: could not write {}: {error}", path.display());
            return ExitCode::FAILURE;
        } else {
            println!("updated {}", path.display());
        }
    }

    if check && drifted {
        eprintln!("run `cargo run -p xtask` to regenerate");
        return ExitCode::FAILURE;
    }
    if !drifted {
        println!("all generated artifacts are up to date");
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grammar_is_in_sync_with_reserved_future() {
        let content = fs::read_to_string(grammar_path()).unwrap();
        assert_eq!(
            render_grammar(&content).unwrap(),
            content,
            "the TextMate reserved-keyword pattern drifted from RESERVED_FUTURE; \
             run `cargo run -p xtask`"
        );
    }

    #[test]
    fn reserved_match_covers_every_reserved_word() {
        let regex = reserved_keyword_match();
        for word in rsts_core::keywords::RESERVED_FUTURE {
            assert!(
                regex.contains(word),
                "`{word}` missing from generated regex"
            );
        }
    }
}
