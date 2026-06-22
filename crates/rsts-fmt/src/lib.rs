pub mod comments;
pub mod config;
pub mod printer;

use std::fs;
use std::path::Path;

use config::Config;
use logos::Logos;
use printer::Printer;
use rsts_core::{lexer::Token, parser::Parser};

pub fn format_source(source: &str, config: &Config) -> String {
    if matches!(config.blank_lines, config::BlankLines::Off) {
        return source.to_string();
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
    p.into_string()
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
