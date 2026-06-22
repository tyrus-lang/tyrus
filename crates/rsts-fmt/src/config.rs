use serde::Deserialize;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IndentStyle {
    Tab,
    Spaces,
}

impl Default for IndentStyle {
    fn default() -> Self {
        Self::Spaces
    }
}

#[derive(Debug, Clone, Deserialize)]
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

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuoteStyle {
    Single,
    Double,
}

impl Default for QuoteStyle {
    fn default() -> Self {
        Self::Double
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArrowParens {
    Always,
    AsNeeded,
}

impl Default for ArrowParens {
    fn default() -> Self {
        Self::Always
    }
}

#[derive(Debug, Clone, Deserialize)]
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

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Semicolons {
    Always,
    None,
}

impl Default for Semicolons {
    fn default() -> Self {
        Self::Always
    }
}

#[derive(Debug, Clone, Deserialize)]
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

#[derive(Debug, Clone, Deserialize)]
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

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default = "default_indent_width")]
    pub indent_width: u8,
    #[serde(default)]
    pub indent_style: IndentStyle,
    #[serde(default = "default_line_width")]
    pub line_width: u16,
    #[serde(default)]
    pub trailing_comma: TrailingComma,
    #[serde(default)]
    pub quote_style: QuoteStyle,
    #[serde(default)]
    pub arrow_parens: ArrowParens,
    #[serde(default)]
    pub brace_style: BraceStyle,
    #[serde(default)]
    pub semicolons: Semicolons,
    #[serde(default = "default_true")]
    pub bracket_spacing: bool,
    #[serde(default)]
    pub array_expand: LiteralExpand,
    #[serde(default)]
    pub object_expand: LiteralExpand,
    #[serde(default)]
    pub blank_lines: BlankLines,
    #[serde(default = "default_true")]
    pub final_newline: bool,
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
            indent_width: 4,
            indent_style: IndentStyle::Spaces,
            line_width: 80,
            trailing_comma: TrailingComma::Es5,
            quote_style: QuoteStyle::Double,
            arrow_parens: ArrowParens::Always,
            brace_style: BraceStyle::SameLine,
            semicolons: Semicolons::Always,
            bracket_spacing: true,
            array_expand: LiteralExpand::Simple,
            object_expand: LiteralExpand::Simple,
            blank_lines: BlankLines::Collapse,
            final_newline: true,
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
