#[cfg(feature = "benchmark-internals")]
pub mod benchmark;
#[path = "comments/comments.rs"]
pub mod comments;
#[path = "config/config.rs"]
pub mod config;
#[path = "fidelity/fidelity.rs"]
mod fidelity;
#[path = "imports/imports.rs"]
mod imports;
#[path = "printer/printer.rs"]
pub mod printer;

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fs;
use std::path::Path;

use config::Config;
use imports::{remove_unused_imports, sort_imports};
use printer::Printer;
use tyrus_core::{ast::*, parser::Parser};

type Anchored = BTreeMap<usize, Vec<(bool, String)>>;

/// Formats `source`. A source that does not parse is returned as it is, and so
/// is one whose formatted text would not be the same program: see
/// [`try_format_source`], which reports it instead.
pub fn format_source(source: &str, config: &Config) -> String {
    try_format_source(source, config).unwrap_or_else(|_| source.to_string())
}

/// Formats `source`, and refuses a result that does not read back as the same
/// program with the same comments. Layout is all a formatter may change.
pub fn try_format_source(source: &str, config: &Config) -> Result<String, String> {
    let Some(mut program) = parse(source) else {
        return Ok(source.to_string());
    };
    let comments = comments::extract_comments(source);
    if config.remove_unused_imports {
        remove_unused_imports(&mut program, source);
    }
    if config.imports_sort {
        sort_imports(&mut program);
    }
    let formatted = format_program(source, config, &program, &comments);
    if !fidelity::is_same_program(&program, &comments, &formatted) {
        return Err(
            "formatting would change what the program means, so it was left as it is: this is a bug in the formatter, please report it"
                .to_string(),
        );
    }
    Ok(formatted)
}

/// Formats a file the command line was asked to format, which has to parse: a
/// file left as it is without a word would pass for a formatted one.
fn format_parsed(source: &str, config: &Config) -> Result<String, String> {
    if parse(source).is_none() {
        return Err(
            "it does not parse, so it was left as it is; run `tyrus check` to see why".to_string(),
        );
    }
    try_format_source(source, config)
}

fn parse(source: &str) -> Option<Program> {
    Parser::from_source(source).ok()?.parse_program().ok()
}

fn format_program(
    source: &str,
    config: &Config,
    program: &Program,
    comments: &[comments::Comment],
) -> String {
    let src_lines: Vec<&str> = source.lines().collect();
    let anchored = anchor_comments(&src_lines, comments);

    let mut p = Printer::new(config.clone(), source);
    p.print_program(program);
    let formatted = p.into_string();

    let needs_source_line_mapping =
        !comments.is_empty() || src_lines.iter().any(|line| line.trim().is_empty());
    if !needs_source_line_mapping {
        return preserve_blank_lines_only(&formatted, &src_lines, &vec![None; src_lines.len()]);
    }

    let line_map = build_line_map(source, &formatted);

    if !comments.is_empty() {
        reinsert_comments(&formatted, &src_lines, &anchored, &line_map, true)
    } else {
        preserve_blank_lines_only(&formatted, &src_lines, &line_map)
    }
}

fn anchor_comments(src_lines: &[&str], comments: &[comments::Comment]) -> Anchored {
    let mut next_code_line = vec![None; src_lines.len() + 1];
    for line in (0..src_lines.len()).rev() {
        let trimmed = src_lines[line].trim();
        next_code_line[line] =
            if !trimmed.is_empty() && !trimmed.starts_with("//") && !trimmed.starts_with("/*") {
                Some(line)
            } else {
                next_code_line[line + 1]
            };
    }
    let mut anchored: Anchored = BTreeMap::new();
    for comment in comments {
        let line = comment.line;
        let trimmed_src = src_lines[line].trim();
        let is_trailing = !trimmed_src.starts_with("//")
            && !trimmed_src.starts_with("/*")
            && !trimmed_src.starts_with("/**");
        let anchor_line = if is_trailing {
            line
        } else {
            next_code_line[line].unwrap_or(line)
        };
        anchored
            .entry(anchor_line)
            .or_default()
            .push((is_trailing, comment.text.trim_end().to_string()));
    }
    anchored
}

fn build_line_map(original: &str, formatted: &str) -> Vec<Option<usize>> {
    let orig_lines: Vec<&str> = original.lines().collect();
    let fmt_lines: Vec<&str> = formatted.lines().collect();

    fn normalize(s: &str) -> String {
        let mut normalized = String::with_capacity(s.len());
        for part in s.split_whitespace() {
            if !normalized.is_empty() {
                normalized.push(' ');
            }
            normalized.push_str(part);
        }
        normalized
    }

    let orig_code: Vec<(usize, String)> = orig_lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| {
            let t = line.trim();
            if t.is_empty() || t.starts_with("//") || t.starts_with("/*") {
                return None;
            }
            let code = if let Some(pos) = t.find("//") {
                t[..pos].trim_end()
            } else {
                t.trim_end()
            };
            Some((i, normalize(code)))
        })
        .collect();

    let fmt_code: Vec<(usize, String)> = fmt_lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| {
            let t = line.trim();
            if t.is_empty() {
                return None;
            }
            Some((i, normalize(t)))
        })
        .collect();

    let mut orig_to_fmt = vec![None; orig_lines.len()];
    let mut used_fmt: Vec<bool> = vec![false; fmt_lines.len()];
    let mut fmt_by_normalized: HashMap<String, VecDeque<usize>> = HashMap::new();
    for (fmt_idx, fmt_norm) in &fmt_code {
        fmt_by_normalized
            .entry(fmt_norm.clone())
            .or_default()
            .push_back(*fmt_idx);
    }
    let mut fmt_by_prefix: HashMap<(&str, &str), VecDeque<usize>> = HashMap::new();
    let mut fmt_by_start: HashMap<&str, VecDeque<usize>> = HashMap::new();
    for (fmt_idx, fmt_norm) in &fmt_code {
        let mut words = fmt_norm.split_whitespace();
        if let Some(first) = words.next() {
            fmt_by_prefix
                .entry((first, words.next().unwrap_or_default()))
                .or_default()
                .push_back(*fmt_idx);
        }
        if fmt_norm.chars().count() >= 5 {
            fmt_by_start
                .entry(fmt_norm.as_str())
                .or_default()
                .push_back(*fmt_idx);
        }
    }
    let mut fmt_by_pipeline: HashMap<String, VecDeque<usize>> = HashMap::new();
    for (fmt_idx, fmt_norm) in &fmt_code {
        if fmt_norm.starts_with("|>") {
            continue;
        }
        let mut combined = fmt_norm.clone();
        let mut next = *fmt_idx + 1;
        while next < fmt_lines.len() {
            let trimmed = fmt_lines[next].trim();
            if !trimmed.starts_with("|>") {
                break;
            }
            combined.push(' ');
            combined.push_str(&normalize(trimmed));
            next += 1;
        }
        fmt_by_pipeline
            .entry(combined)
            .or_default()
            .push_back(*fmt_idx);
    }

    for (orig_idx, orig_norm) in &orig_code {
        if let Some(fmt_idx) = fmt_by_normalized
            .get_mut(orig_norm)
            .and_then(VecDeque::pop_front)
        {
            orig_to_fmt[*orig_idx] = Some(fmt_idx);
            used_fmt[fmt_idx] = true;
        }
    }

    for (orig_idx, orig_norm) in &orig_code {
        if orig_to_fmt[*orig_idx].is_some() || !orig_norm.contains("|>") {
            continue;
        }
        let Some(candidates) = fmt_by_pipeline.get_mut(orig_norm) else {
            continue;
        };
        while let Some(fmt_idx) = candidates.pop_front() {
            if used_fmt[fmt_idx] {
                continue;
            }
            orig_to_fmt[*orig_idx] = Some(fmt_idx);
            used_fmt[fmt_idx] = true;
            break;
        }
    }

    for (orig_idx, orig_norm) in &orig_code {
        if orig_to_fmt[*orig_idx].is_some() {
            continue;
        }
        let mut combined = orig_norm.clone();
        let mut next = *orig_idx + 1;
        let mut has_pipe_segment = false;
        while next < orig_lines.len() {
            let trimmed = orig_lines[next].trim();
            if !trimmed.starts_with("|>") {
                break;
            }
            combined.push(' ');
            combined.push_str(&normalize(trimmed));
            has_pipe_segment = true;
            next += 1;
        }
        if !has_pipe_segment {
            continue;
        }
        let Some(candidates) = fmt_by_normalized.get_mut(&combined) else {
            continue;
        };
        while let Some(fmt_idx) = candidates.pop_front() {
            if used_fmt[fmt_idx] {
                continue;
            }
            orig_to_fmt[*orig_idx] = Some(fmt_idx);
            used_fmt[fmt_idx] = true;
            break;
        }
    }

    for (orig_idx, orig_norm) in &orig_code {
        if orig_to_fmt[*orig_idx].is_some() {
            continue;
        }
        let mut words = orig_norm.split_whitespace();
        let Some(first) = words.next() else {
            continue;
        };
        let prefix = (first, words.next().unwrap_or_default());
        if let Some(candidates) = fmt_by_prefix.get_mut(&prefix) {
            while let Some(fmt_idx) = candidates.pop_front() {
                if used_fmt[fmt_idx] {
                    continue;
                }
                orig_to_fmt[*orig_idx] = Some(fmt_idx);
                used_fmt[fmt_idx] = true;
                break;
            }
        }
    }

    for (orig_idx, orig_norm) in &orig_code {
        if orig_to_fmt[*orig_idx].is_some() {
            continue;
        }
        let mut best: Option<(usize, &str)> = None;
        for (start, character) in orig_norm.char_indices() {
            let end = start + character.len_utf8();
            if end < 5 {
                continue;
            }
            let prefix = &orig_norm[..end];
            let Some(candidates) = fmt_by_start.get_mut(prefix) else {
                continue;
            };
            while candidates.front().is_some_and(|fmt_idx| used_fmt[*fmt_idx]) {
                candidates.pop_front();
            }
            if let Some(fmt_idx) = candidates.front().copied()
                && best.is_none_or(|(best_idx, _)| fmt_idx < best_idx)
            {
                best = Some((fmt_idx, prefix));
            }
        }
        if let Some((fmt_idx, prefix)) = best {
            if let Some(candidates) = fmt_by_start.get_mut(prefix) {
                candidates.pop_front();
            }
            orig_to_fmt[*orig_idx] = Some(fmt_idx);
            used_fmt[fmt_idx] = true;
        }
    }

    orig_to_fmt
}

fn reinsert_comments(
    formatted: &str,
    orig_lines: &[&str],
    anchored: &Anchored,
    orig_to_fmt: &[Option<usize>],
    preserve_blank_lines: bool,
) -> String {
    let fmt_lines: Vec<&str> = formatted.lines().collect();

    let mut orig_blank_before: Vec<bool> = vec![false; orig_lines.len()];
    let mut blank_before_comments: Vec<bool> = vec![false; orig_lines.len()];
    let mut blank_after_comments: Vec<bool> = vec![false; orig_lines.len()];
    if preserve_blank_lines {
        for (i, _line) in orig_lines.iter().enumerate() {
            let trimmed = orig_lines[i].trim();
            if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with("/*") {
                continue;
            }
            if i == 0 {
                continue;
            }
            let mut j = i - 1;
            if orig_lines[j].trim().is_empty() {
                blank_after_comments[i] = true;
                j = j.saturating_sub(1);
            }
            while j > 0 {
                let t = orig_lines[j].trim();
                if t.starts_with("//") || t.starts_with("/*") {
                    j -= 1;
                } else {
                    break;
                }
            }
            if j > 0 && orig_lines[j].trim().is_empty() {
                blank_before_comments[i] = true;
            }
            orig_blank_before[i] = blank_before_comments[i] || blank_after_comments[i];
        }
    }

    let fmt_to_orig: Vec<Option<usize>> = {
        let mut rev = vec![None; fmt_lines.len()];
        for (orig, fmt) in orig_to_fmt.iter().enumerate() {
            if let Some(f) = fmt {
                rev[*f] = Some(orig);
            }
        }
        rev
    };

    let mut leading_for_fmt: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let mut trailing_for_fmt: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let mut unplaced: Vec<String> = Vec::new();

    for (&anchor_line, comments) in anchored {
        if let Some(fmt_line) = orig_to_fmt.get(anchor_line).copied().flatten() {
            for (is_trailing, text) in comments {
                if *is_trailing {
                    let fmt_line = trailing_comment_line(&fmt_lines, fmt_line);
                    trailing_for_fmt
                        .entry(fmt_line)
                        .or_default()
                        .push(text.clone());
                } else {
                    leading_for_fmt
                        .entry(fmt_line)
                        .or_default()
                        .push(text.clone());
                }
            }
        } else {
            let next = (anchor_line + 1..orig_to_fmt.len()).find_map(|line| orig_to_fmt[line]);
            let previous = (0..anchor_line).rev().find_map(|line| orig_to_fmt[line]);
            for (is_trailing, text) in comments {
                let (placed, line) = match (*is_trailing, previous, next) {
                    (true, Some(line), _) => (
                        &mut trailing_for_fmt,
                        trailing_comment_line(&fmt_lines, line),
                    ),
                    (_, _, Some(line)) => (&mut leading_for_fmt, line),
                    _ => {
                        unplaced.push(text.clone());
                        continue;
                    }
                };
                placed.entry(line).or_default().push(text.clone());
            }
        }
    }

    let inside_text = lines_inside_a_token(formatted);
    let mut result: Vec<String> = Vec::new();
    let mut last_was_blank = false;

    for (fmt_idx, line) in fmt_lines.iter().enumerate() {
        if inside_text.contains(&fmt_idx) {
            match trailing_for_fmt.remove(&fmt_idx) {
                Some(comments) => result.push(format!("{line}  {}", comments.join("  "))),
                None => result.push((*line).to_string()),
            }
            last_was_blank = false;
            continue;
        }
        let trimmed = line.trim();

        if trimmed.is_empty() {
            if !last_was_blank {
                result.push(String::new());
                last_was_blank = true;
            }
            continue;
        }
        last_was_blank = false;

        let indent = " ".repeat(line.len() - line.trim_start().len());

        if preserve_blank_lines
            && let Some(orig_idx) = fmt_to_orig[fmt_idx]
            && blank_before_comments[orig_idx]
            && result.last().is_some_and(|l| !l.trim().is_empty())
        {
            result.push(String::new());
        }

        if let Some(comments) = leading_for_fmt.remove(&fmt_idx) {
            for c in &comments {
                result.push(format!("{indent}{c}"));
            }
        }

        if preserve_blank_lines
            && let Some(orig_idx) = fmt_to_orig[fmt_idx]
            && blank_after_comments[orig_idx]
            && result.last().is_some_and(|l| !l.trim().is_empty())
        {
            result.push(String::new());
        }

        let is_code = !trimmed.starts_with("//") && !trimmed.starts_with("/*");
        if is_code {
            if let Some(comments) = trailing_for_fmt.remove(&fmt_idx) {
                // Nothing can follow a `//` comment on its line, so when there are
                // more of them only the last one stays at the end.
                let (inline, own_line) = match comments.split_last() {
                    Some((last, others)) if others.iter().any(|text| text.starts_with("//")) => {
                        (last.clone(), others)
                    }
                    _ => (comments.join("  "), &[][..]),
                };
                for comment in own_line {
                    result.push(format!("{indent}{comment}"));
                }
                result.push(format!("{}  {inline}", line.trim_end()));
            } else {
                result.push(line.to_string());
            }
        } else {
            result.push(line.to_string());
        }
    }

    for c in &unplaced {
        result.push(c.clone());
    }
    for (_, comments) in leading_for_fmt {
        for c in &comments {
            result.push(c.clone());
        }
    }
    for (_, comments) in trailing_for_fmt {
        for c in &comments {
            result.push(c.clone());
        }
    }

    let mut out = result.join("\n");
    if formatted.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// The lines that begin inside a token, which are the text of a template
/// literal: their blanks belong to the program.
fn lines_inside_a_token(formatted: &str) -> BTreeSet<usize> {
    let mut lines = BTreeSet::new();
    let mut line = 0;
    let mut scanned = 0;
    for (_, range) in tyrus_core::lexer::lex_spanned(formatted).unwrap_or_default() {
        let breaks = |text: &str| text.bytes().filter(|byte| *byte == b'\n').count();
        line += breaks(&formatted[scanned..range.start]);
        let inside = breaks(&formatted[range.clone()]);
        lines.extend(line + 1..=line + inside);
        line += inside;
        scanned = range.end;
    }
    lines
}

fn trailing_comment_line(fmt_lines: &[&str], fmt_line: usize) -> usize {
    let mut end = fmt_line;
    let mut next = fmt_line + 1;
    while next < fmt_lines.len() && fmt_lines[next].trim_start().starts_with("|>") {
        end = next;
        next += 1;
    }
    end
}

fn preserve_blank_lines_only(
    formatted: &str,
    orig_lines: &[&str],
    orig_to_fmt: &[Option<usize>],
) -> String {
    let fmt_lines: Vec<&str> = formatted.lines().collect();

    let mut orig_blank_before: Vec<bool> = vec![false; orig_lines.len()];
    for (i, line) in orig_lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with("/*") {
            continue;
        }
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
        orig_blank_before[i] = blank_before;
    }

    let fmt_to_orig: Vec<Option<usize>> = {
        let mut rev = vec![None; fmt_lines.len()];
        for (orig, fmt) in orig_to_fmt.iter().enumerate() {
            if let Some(f) = fmt {
                rev[*f] = Some(orig);
            }
        }
        rev
    };

    let inside_text = lines_inside_a_token(formatted);
    let mut result: Vec<String> = Vec::new();
    let mut last_was_blank = false;

    for (fmt_idx, line) in fmt_lines.iter().enumerate() {
        if inside_text.contains(&fmt_idx) {
            result.push((*line).to_string());
            last_was_blank = false;
            continue;
        }
        let trimmed = line.trim();

        if trimmed.is_empty() {
            if !last_was_blank {
                result.push(String::new());
                last_was_blank = true;
            }
            continue;
        }
        last_was_blank = false;

        if let Some(orig_idx) = fmt_to_orig[fmt_idx]
            && orig_blank_before[orig_idx]
            && result.last().is_some_and(|l| !l.trim().is_empty())
        {
            result.push(String::new());
        }

        result.push(line.to_string());
    }

    if formatted.ends_with('\n') && !result.last().is_none_or(std::string::String::is_empty) {
        result.push(String::new());
    }

    result.join("\n")
}

pub fn format_file(path: &Path, config_dir: Option<&Path>) -> Result<String, String> {
    let source = fs::read_to_string(path)
        .map_err(|e| format!("error: could not read `{}`: {e}", path.display()))?;

    let dir = config_dir.unwrap_or_else(|| path.parent().unwrap_or(Path::new(".")));
    let config = Config::load(dir);

    format_parsed(&source, &config).map_err(|error| format!("error: {}: {error}", path.display()))
}

fn collect_tyrus_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    let src_dir = dir.join("src");
    if !src_dir.is_dir() {
        return files;
    }
    collect_tyrus_files_rec(&src_dir, &mut files);
    files
}

fn collect_tyrus_files_rec(dir: &Path, files: &mut Vec<std::path::PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_tyrus_files_rec(&path, files);
            } else if path.extension().is_some_and(|e| e == "tyr") {
                files.push(path);
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct FormattedProject {
    /// The path and the formatted text of each file.
    pub files: Vec<(String, String)>,
    pub refused: Vec<String>,
}

/// Formats every source of the project. A file whose formatted
/// text would not be the same program is reported in `refused` instead.
pub fn format_project(dir: &Path) -> Result<FormattedProject, String> {
    let config = Config::load(dir);
    let mut project = FormattedProject::default();

    let files = collect_tyrus_files(dir);
    if files.is_empty() {
        return Err(format!(
            "error: no .tyr files found in '{}'",
            dir.join("src").display()
        ));
    }

    for file in files {
        let source = fs::read_to_string(&file)
            .map_err(|e| format!("error: could not read `{}`: {e}", file.display()))?;
        match format_parsed(&source, &config) {
            Ok(formatted) => project
                .files
                .push((file.to_string_lossy().to_string(), formatted)),
            Err(error) => project
                .refused
                .push(format!("error: {}: {error}", file.display())),
        }
    }

    Ok(project)
}

#[cfg(test)]
mod utility_type_fmt_tests {
    use super::*;
    use crate::config::Config;

    fn fmt(source: &str) -> String {
        format_source(source, &Config::default())
    }

    #[test]
    fn line_map_pairs_duplicate_lines_in_source_order() {
        assert_eq!(
            build_line_map(
                "const value = 1;\nconst value = 1;",
                "const value = 1;\nconst value = 1;"
            ),
            vec![Some(0), Some(1)]
        );
    }

    #[test]
    fn line_map_matches_pipeline_chains_in_either_layout() {
        assert_eq!(
            build_line_map(
                "const result = value |> first |> second;",
                "const result = value\n|> first\n|> second;"
            ),
            vec![Some(0)]
        );
        assert_eq!(
            build_line_map(
                "const result = value\n|> first\n|> second;",
                "const result = value |> first |> second;"
            ),
            vec![Some(0), None, None]
        );
    }

    #[test]
    fn formats_generic_and_utility_type_forms() {
        let out = fmt("type Ret<T> = T extends (x: i32) => infer R ? R : never;\n\
             interface Admin<T> extends User, Timestamps { role: T; keys: keyof T; }\n\
             type Cfg = Partial<Pick<User, keyof User>>;\n");
        assert!(out.contains("type Ret<T> ="));
        assert!(out.contains("T extends (i32) => infer R ? R : never"));
        assert!(out.contains("interface Admin<T> extends User, Timestamps"));
        assert!(out.contains("keyof T"));
        assert!(out.contains("Partial<Pick<User, keyof User>>"));
        assert_eq!(out, fmt(&out), "formatter must be idempotent");
    }

    #[test]
    fn formats_jsx_attributes_one_per_line_without_treating_url_slashes_as_comments() {
        let source = r#"export const DocsCard = () => (
    <a class="docs-card" href="https://tyruslang.org/modules/web/" target="_blank" rel="noreferrer" aria-label="Read the tyrus:web documentation">
        <span class="docs-card-copy"><strong>tyrus:web documentation</strong><span>Signals, components, and routing</span></span>
    </a>
);
"#;
        let out = fmt(source);
        assert!(
            out.contains("        <a\n            class=\"docs-card\"\n"),
            "{out}"
        );
        assert!(
            out.contains("            href=\"https://tyruslang.org/modules/web/\"\n"),
            "{out}"
        );
        assert!(
            out.contains("            aria-label=\"Read the tyrus:web documentation\"\n        >"),
            "{out}"
        );
        assert_eq!(
            out.matches("https://tyruslang.org/modules/web/").count(),
            1,
            "{out}"
        );
        assert!(
            !out.contains("//tyruslang.org/modules/web/\" target="),
            "{out}"
        );
        assert_eq!(out, fmt(&out), "formatter must be idempotent");
    }

    #[test]
    fn formats_button_attributes_and_event_handlers_on_separate_lines() {
        let out = fmt(
            "const CounterButton = () => <button class=\"bg-rose-600/70 text-white hover:bg-rose-500/80\" type=\"button\" aria-label=\"Decrease count\" onClick={() => count--}>-</button>;",
        );
        assert!(out.contains("<button\n"), "{out}");
        assert!(
            out.contains("class=\"bg-rose-600/70 text-white hover:bg-rose-500/80\"\n"),
            "{out}"
        );
        assert!(out.contains("type=\"button\"\n"), "{out}");
        assert!(out.contains("aria-label=\"Decrease count\"\n"), "{out}");
        assert!(out.contains("onClick={() => {\n"), "{out}");
        assert!(out.contains("return count--;\n"), "{out}");
        assert!(out.contains("\n        >-</button>"), "{out}");
        assert_eq!(out, fmt(&out), "formatter must be idempotent");
    }

    #[test]
    fn jsx_attributes_can_remain_inline_when_configured() {
        let source = "const Link = () => <a href=\"https://example.com\">Docs</a>;";
        let config: Config =
            serde_json::from_str(r#"{ "jsx_attributes_per_line": false }"#).unwrap();
        let out = format_source(source, &config);
        assert!(
            out.contains("<a href=\"https://example.com\">Docs</a>"),
            "{out}"
        );
    }

    #[test]
    fn keeps_jsx_attributes_inline_when_the_opening_tag_fits_line_width() {
        let source = "const Button = () => <button type=\"button\" aria-label=\"Add\">+</button>;";
        let out = fmt(source);
        assert!(
            out.contains("<button type=\"button\" aria-label=\"Add\">+</button>"),
            "{out}"
        );
    }

    #[test]
    fn preserves_compact_match_arms() {
        let out = fmt(
            "function classify(score: i32): string { match (score) { 1 => \"one\"; _ => \"other\"; } }",
        );
        assert!(out.contains("1 => \"one\";"), "{out}");
        assert!(out.contains("_ => \"other\";"), "{out}");
    }

    #[test]
    fn formats_behavior_interfaces_and_shorthand_bindings() {
        let out = fmt("interface User { age: u32; }\n\
             interface UserMethods at User { isAdult(user: User): boolean { return user.age >= 18; } }\n\
             const ageText = (user: User): string => user.age.toString();\n\
             interface UserText at User { ageText; }\n");
        assert!(out.contains("interface UserMethods at User"));
        assert!(out.contains("isAdult(user: User): boolean"));
        assert!(out.contains("interface UserText at User"));
        assert!(out.contains("ageText;"));
        assert_eq!(out, fmt(&out), "formatter must be idempotent");
    }

    #[test]
    fn formats_every_import_and_export_form() {
        let out = fmt(concat!(
            "import sum, { minus as sub } from \"./math\";\n",
            "import * as math from \"./math\";\n",
            "const local: i32 = sub(3, 1) + math.scale(2);\n",
            "export { local };\n",
            "export { local as alias };\n",
            "export { add as plus } from \"./math\";\n",
            "export * from \"./extra\";\n",
            "export const shown: i32 = 2;\n",
            "export default sum;\n",
        ));
        assert!(out.contains("import sum, { minus as sub } from \"./math\";"));
        assert!(out.contains("import * as math from \"./math\";"));
        assert!(out.contains("export { local, local as alias };"));
        assert!(out.contains("export { add as plus } from \"./math\";"));
        assert!(out.contains("export * from \"./extra\";"));
        assert!(out.contains("export const shown: i32 = 2;"));
        assert!(out.contains("export default sum;"));
        assert_eq!(out, fmt(&out), "formatter must be idempotent");
    }

    #[test]
    fn formats_the_protect_export_modifier() {
        let out = fmt(concat!(
            "const hidden: i32 = 1;\n",
            "const shared: i32 = 2;\n",
            "export protect { hidden, shared as alias };\n",
            "export { shared };\n",
            "export protect const near: i32 = 3;\n",
            "export protect function helper(): void {}\n",
        ));
        assert!(
            out.contains("export protect { hidden, shared as alias };"),
            "got: {out}"
        );
        assert!(
            out.contains("export { shared };"),
            "a public clause must not be merged into the protected one, got: {out}"
        );
        assert!(
            out.contains("export protect const near: i32 = 3;"),
            "got: {out}"
        );
        assert!(
            out.contains("export protect function helper()"),
            "got: {out}"
        );
        assert_eq!(out, fmt(&out), "formatter must be idempotent");
    }

    /// The printer used to drop `readonly` from every interface field, with any
    /// name, so running the formatter silently removed the guarantee.
    #[test]
    fn formats_keeps_readonly_on_an_interface_field() {
        let out = fmt("interface Config {\nreadonly id: i32;\nname: string;\n}\n");
        assert!(out.contains("readonly id: i32;"), "got: {out}");
        assert!(out.contains("name: string;"), "got: {out}");
        assert_eq!(out, fmt(&out), "formatter must be idempotent");
    }

    #[test]
    fn formats_reserved_words_used_as_field_names() {
        let out = fmt(concat!(
            "interface Event {\n",
            "readonly const: string;\n",
            "readonly: string;\n",
            "type: string;\n",
            "match?: i32;\n",
            "}\n",
            "type Inline = { type: string; interface: i32; };\n",
        ));
        assert!(out.contains("readonly const: string;"), "got: {out}");
        assert!(
            out.contains("\n    readonly: string;"),
            "a field named `readonly` must not gain a modifier, got: {out}"
        );
        assert!(out.contains("type: string;"), "got: {out}");
        assert!(out.contains("match?: i32;"), "got: {out}");
        assert!(out.contains("interface: i32;"), "got: {out}");
        assert_eq!(out, fmt(&out), "formatter must be idempotent");
    }

    #[test]
    fn an_export_clause_keeps_the_import_it_refers_to() {
        let out = fmt("import sum from \"./math\";\nexport default sum;\n");
        assert!(
            out.contains("import sum from \"./math\";"),
            "the import backing the export must survive, got: {out}"
        );
    }

    #[test]
    fn formats_dynamic_map_type() {
        let out = fmt("type Scores = Record<string, i32>;\n");
        assert!(out.contains("type Scores = Record<string, i32>"));
        assert_eq!(out, fmt(&out), "formatter must be idempotent");
    }

    #[test]
    fn formats_set_and_map_collections() {
        let out = fmt(
            "type Ids = Set<i32>;\ntype Scores = Map<string, i32>;\nconst run = (): void => {\nlet s: Ids = Set<i32>([1, 2]);\nlet m: Scores = Map<string, i32>();\nconsole.log(s.size);\nconsole.log(m.size);\n};\n",
        );
        assert!(out.contains("type Ids = Set<i32>"));
        assert!(out.contains("type Scores = Map<string, i32>"));
        assert!(out.contains("Set<i32>([1, 2])"));
        assert!(out.contains("Map<string, i32>()"));
        assert_eq!(out, fmt(&out), "formatter must be idempotent");
    }

    #[test]
    fn preserves_a_middle_switch_default() {
        let out = fmt(
            "switch (1) { case 1: { break; } default: { console.log(\"d\"); } case 2: { break; } }\n",
        );
        let first_case = out.find("case 1").unwrap();
        let default = out.find("default").unwrap();
        let second_case = out.find("case 2").unwrap();
        assert!(first_case < default && default < second_case);
        assert_eq!(out, fmt(&out), "formatter must be idempotent");
    }

    #[test]
    fn preserves_typed_numeric_literal_suffixes() {
        let out = fmt("const byte = 10u8; const ratio = 3.14f32;\n");
        assert!(out.contains("10u8"));
        assert!(out.contains("3.14f32"));
        assert_eq!(out, fmt(&out), "formatter must be idempotent");
    }
}
