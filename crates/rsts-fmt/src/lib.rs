pub mod comments;
pub mod config;
pub mod printer;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use config::Config;
use logos::Logos;
use printer::Printer;
use rsts_core::{lexer::Token, parser::Parser};

/// A comment together with a flag indicating whether it trailed code on the
/// same source line.
type Anchored = BTreeMap<usize, Vec<(bool, String)>>;

pub fn format_source(source: &str, config: &Config) -> String {
    if matches!(config.blank_lines, config::BlankLines::Off) {
        return source.to_string();
    }

    let comments = comments::extract_comments(source);

    // Compute an anchor for each comment: the 0-based index of the next code
    // line (non-comment, non-blank) in the original source.  Anchors are
    // sequence positions, not raw line numbers.
    let src_lines: Vec<&str> = source.lines().collect();
    let mut code_line_of: Vec<Option<usize>> = vec![None; src_lines.len()];
    let mut seq = 0usize;
    for (i, line) in src_lines.iter().enumerate() {
        let t = line.trim();
        if !t.is_empty() && !t.starts_with("//") && !t.starts_with("/*") {
            code_line_of[i] = Some(seq);
            seq += 1;
        }
    }

    let mut anchored: Anchored = BTreeMap::new();
    for comment in &comments {
        let line = comment.line;
        // Find the next code line after this comment and get its sequence
        // position.
        let anchor_seq = src_lines[line..]
            .iter()
            .enumerate()
            .find_map(|(offset, l)| {
                let t = l.trim();
                if !t.is_empty() && !t.starts_with("//") && !t.starts_with("/*") {
                    code_line_of[line + offset]
                } else {
                    None
                }
            })
            .unwrap_or(seq);
        // A comment is trailing when its source line contains code before the
        // comment marker.
        let trimmed_src = src_lines[line].trim();
        let is_trailing = !trimmed_src.starts_with("//") && !trimmed_src.starts_with("/*");
        anchored
            .entry(anchor_seq)
            .or_default()
            .push((is_trailing, comment.text.trim_end().to_string()));
    }

    let tokens: Vec<Token> = Token::lexer(source)
        .filter_map(|result| result.ok())
        .collect();

    let mut parser = Parser::new(tokens);
    let program = match parser.parse_program() {
        Ok(p) => p,
        Err(_) => return source.to_string(),
    };

    let mut p = Printer::new(config.clone());
    p.print_program(&program);
    let mut formatted = p.into_string();

    if matches!(config.blank_lines, config::BlankLines::Collapse) {
        formatted = preserve_original_blank_lines(source, &formatted);
    }

    if !comments.is_empty() {
        formatted = reinsert_comments(&formatted, &anchored);
    }

    formatted
}

fn reinsert_comments(formatted: &str, anchored: &Anchored) -> String {
    let fmt_lines: Vec<&str> = formatted.lines().collect();
    let mut result: Vec<String> = Vec::new();

    let mut ordered: Vec<usize> = anchored.keys().copied().collect();
    ordered.sort();
    let mut ai = 0usize;
    let mut seq = 0usize;

    for fmt_line in &fmt_lines {
        let trimmed = fmt_line.trim();
        let is_code =
            !trimmed.is_empty() && !trimmed.starts_with("//") && !trimmed.starts_with("/*");

        // Draining already-processed anchors that are *behind* the current
        // position (they belonged to code lines the formatter eliminated).
        while ai < ordered.len() && ordered[ai] < seq {
            for (_trailing, text) in &anchored[&ordered[ai]] {
                result.push(text.clone());
            }
            ai += 1;
        }

        if is_code {
            // Insert all leading comments anchored to this code line.
            let indent = " ".repeat(fmt_line.len() - fmt_line.trim_start().len());
            if ai < ordered.len() && ordered[ai] == seq {
                for (trailing, text) in &anchored[&seq] {
                    if !trailing {
                        result.push(format!("{indent}{text}"));
                    }
                }
            }

            // The code line itself, with trailing comments appended.
            if ai < ordered.len() && ordered[ai] == seq {
                let trail: Vec<&str> = anchored[&seq]
                    .iter()
                    .filter_map(|(t, txt)| if *t { Some(txt.as_str()) } else { None })
                    .collect();
                if trail.is_empty() {
                    result.push(fmt_line.to_string());
                } else {
                    let line = fmt_line.trim_end();
                    result.push(format!("{}  {}", line, trail.join("  ")));
                }
                ai += 1;
            } else {
                result.push(fmt_line.to_string());
            }
            seq += 1;
        } else {
            result.push(fmt_line.to_string());
        }
    }

    // Flush remaining.
    while ai < ordered.len() {
        for (_trailing, text) in &anchored[&ordered[ai]] {
            result.push(text.clone());
        }
        ai += 1;
    }

    let mut out = result.join("\n");
    if formatted.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn preserve_original_blank_lines(original: &str, formatted: &str) -> String {
    let orig_lines: Vec<&str> = original.lines().collect();
    let fmt_lines: Vec<&str> = formatted.lines().collect();

    let mut orig_blank_before = Vec::new();
    let mut orig_indents: Vec<usize> = Vec::new();
    for (i, line) in orig_lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with("/*") {
            continue;
        }
        // Scan backwards past comment-only lines to find the actual previous
        // content line; blank_before is true only if that line is blank.
        let blank_before = if i == 0 {
            false
        } else {
            let mut j = i - 1;
            while j > 0 {
                let t = orig_lines[j].trim();
                if t.starts_with("//") || t.starts_with("/*") {
                    j -= 1;
                } else {
                    break;
                }
            }
            orig_lines[j].trim().is_empty()
        };
        orig_blank_before.push(blank_before);
        orig_indents.push(line.len() - line.trim_start().len());
    }

    let mut result: Vec<String> = Vec::new();
    let mut content_idx = 0;

    for fmt_line in &fmt_lines {
        if fmt_line.trim().is_empty() {
            if result.last().map_or(true, |l| !l.trim().is_empty()) {
                result.push(String::new());
            }
            continue;
        }

        let fmt_indent = fmt_line.len() - fmt_line.trim_start().len();
        let is_new_group =
            content_idx >= orig_indents.len() || fmt_indent <= orig_indents[content_idx];

        if is_new_group && content_idx < orig_blank_before.len() {
            if orig_blank_before[content_idx] {
                if result.last().map_or(true, |l| !l.trim().is_empty()) {
                    result.push(String::new());
                }
            }
            content_idx += 1;
        }

        result.push(fmt_line.to_string());
    }

    if formatted.ends_with('\n') && !result.last().map_or(true, |l| l.is_empty()) {
        result.push(String::new());
    }

    result.join("\n")
}

pub fn format_file(path: &Path, config_dir: Option<&Path>) -> Result<String, String> {
    let source = fs::read_to_string(path)
        .map_err(|e| format!("error: could not read `{}`: {e}", path.display()))?;

    let dir = config_dir.unwrap_or_else(|| path.parent().unwrap_or(Path::new(".")));
    let config = Config::load(dir);

    Ok(format_source(&source, &config))
}

fn collect_rsts_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    let src_dir = dir.join("src");
    if !src_dir.is_dir() {
        return files;
    }
    collect_rsts_files_rec(&src_dir, &mut files);
    files
}

fn collect_rsts_files_rec(dir: &Path, files: &mut Vec<std::path::PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_rsts_files_rec(&path, files);
            } else if path.extension().is_some_and(|e| e == "rsts") {
                files.push(path);
            }
        }
    }
}

pub fn format_project(dir: &Path) -> Result<Vec<(String, String)>, String> {
    let config = Config::load(dir);
    let mut results = Vec::new();

    let files = collect_rsts_files(dir);
    if files.is_empty() {
        return Err(format!(
            "error: no .rsts files found in '{}'",
            dir.join("src").display()
        ));
    }

    for file in files {
        let source = fs::read_to_string(&file)
            .map_err(|e| format!("error: could not read `{}`: {e}", file.display()))?;
        let formatted = format_source(&source, &config);
        results.push((file.to_string_lossy().to_string(), formatted));
    }

    Ok(results)
}
