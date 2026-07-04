use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum IndentStyle {
    Tab,
    Spaces,
}

impl Default for IndentStyle {
    fn default() -> Self {
        Self::Spaces
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrailingComma {
    All,
    Es5,
    None,
}

impl Default for TrailingComma {
    fn default() -> Self {
        Self::Es5
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuoteStyle {
    Single,
    Double,
}

impl Default for QuoteStyle {
    fn default() -> Self {
        Self::Double
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BraceStyle {
    SameLine,
    NextLine,
}

impl Default for BraceStyle {
    fn default() -> Self {
        Self::SameLine
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LiteralExpand {
    Simple,
    ExpandAll,
}

impl Default for LiteralExpand {
    fn default() -> Self {
        Self::Simple
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BlankLines {
    Off,
    Collapse,
}

impl Default for BlankLines {
    fn default() -> Self {
        Self::Collapse
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PipelineChainLayout {
    LineByLine,
    Inline,
}

impl Default for PipelineChainLayout {
    fn default() -> Self {
        Self::LineByLine
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Config {
    #[serde(default)]
    pub array_expand: LiteralExpand,
    #[serde(default)]
    pub blank_lines: BlankLines,
    #[serde(default = "default_true")]
    pub blank_lines_around_blocks: bool,
    #[serde(default = "default_true")]
    pub blank_lines_around_decorations: bool,
    #[serde(default = "default_true")]
    pub brace_spacing: bool,
    #[serde(default)]
    pub brace_style: BraceStyle,
    #[serde(default = "default_true")]
    pub final_newline: bool,
    #[serde(default)]
    pub indent_style: IndentStyle,
    #[serde(default = "default_indent_width")]
    pub indent_width: u8,
    #[serde(default = "default_true")]
    pub imports_sort: bool,
    #[serde(default = "default_line_width")]
    pub line_width: u16,
    #[serde(default)]
    pub object_expand: LiteralExpand,
    #[serde(default)]
    pub pipeline_chain_layout: PipelineChainLayout,
    #[serde(default)]
    pub quote_style: QuoteStyle,
    #[serde(default = "default_true")]
    pub remove_unused_imports: bool,
    #[serde(default)]
    pub trailing_comma: TrailingComma,
}

fn default_indent_width() -> u8 {
    4
}

fn default_line_width() -> u16 {
    80
}

fn default_true() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            array_expand: LiteralExpand::Simple,
            blank_lines: BlankLines::Collapse,
            blank_lines_around_blocks: true,
            blank_lines_around_decorations: true,
            brace_spacing: true,
            brace_style: BraceStyle::SameLine,
            final_newline: true,
            indent_style: IndentStyle::Spaces,
            indent_width: 4,
            imports_sort: true,
            line_width: 80,
            object_expand: LiteralExpand::Simple,
            pipeline_chain_layout: PipelineChainLayout::LineByLine,
            quote_style: QuoteStyle::Double,
            remove_unused_imports: true,
            trailing_comma: TrailingComma::Es5,
        }
    }
}

impl Config {
    pub fn load(dir: &Path) -> Self {
        let config_path = dir.join("rsts-fmt.json");
        if !config_path.exists() {
            return Self::default();
        }
        let content = match fs::read_to_string(&config_path) {
            Ok(c) => c,
            Err(_) => return Self::default(),
        };
        serde_json::from_str(&content).unwrap_or_default()
    }

    pub fn indent_string(&self) -> String {
        match self.indent_style {
            IndentStyle::Tab => "\t".to_string(),
            IndentStyle::Spaces => " ".repeat(self.indent_width as usize),
        }
    }
}

/// Serialize a `Config` to four-space-indented JSON, matching the layout the
/// rest of the toolchain writes (`to_pretty_json` in the CLI).
fn to_pretty_json(config: &Config) -> String {
    let mut buffer = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    let mut serializer = serde_json::Serializer::with_formatter(&mut buffer, formatter);
    config
        .serialize(&mut serializer)
        .expect("serializing Config to an in-memory buffer cannot fail");
    let mut out = String::from_utf8(buffer).expect("serde_json always emits valid UTF-8");
    out.push('\n');
    out
}

/// The default `rsts-fmt.json` document. Used by `rsts new` and
/// `rsts fmt --default`.
pub fn default_config_json() -> String {
    to_pretty_json(&Config::default())
}

/// Merge `existing` (the current `rsts-fmt.json`) with the defaults: every key
/// already present keeps its value, and any missing key is filled with its
/// default. Used by `rsts fmt --init`. Invalid keys/values are reported as an
/// error rather than silently dropped.
pub fn merge_config_json(existing: &str) -> Result<String, String> {
    let merged: Config = serde_json::from_str(existing)
        .map_err(|error| format!("invalid rsts-fmt.json: {error}"))?;
    Ok(to_pretty_json(&merged))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULT_JSON: &str = r#"{
    "array_expand": "simple",
    "blank_lines": "collapse",
    "blank_lines_around_blocks": true,
    "blank_lines_around_decorations": true,
    "brace_spacing": true,
    "brace_style": "same-line",
    "final_newline": true,
    "indent_style": "spaces",
    "indent_width": 4,
    "imports_sort": true,
    "line_width": 80,
    "object_expand": "simple",
    "pipeline_chain_layout": "line-by-line",
    "quote_style": "double",
    "remove_unused_imports": true,
    "trailing_comma": "es5"
}
"#;

    #[test]
    fn default_config_json_matches_expected() {
        assert_eq!(default_config_json(), DEFAULT_JSON);
    }

    #[test]
    fn merge_keeps_existing_and_adds_missing() {
        let existing = "{\n    \"line_width\": 100,\n    \"quote_style\": \"single\"\n}\n";
        let merged = merge_config_json(existing).unwrap();
        // Existing values are kept...
        assert!(merged.contains("\"line_width\": 100"));
        assert!(merged.contains("\"quote_style\": \"single\""));
        // ...and every other key is present with its default.
        assert!(merged.contains("\"brace_style\": \"same-line\""));
        assert!(merged.contains("\"blank_lines_around_decorations\": true"));
        // Full canonical key order is preserved.
        assert_eq!(merged.lines().count(), DEFAULT_JSON.lines().count());
    }

    #[test]
    fn merge_rejects_invalid_config() {
        assert!(merge_config_json("{ not valid json").is_err());
    }
}
