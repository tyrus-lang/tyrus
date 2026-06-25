use serde::Deserialize;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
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
#[serde(rename_all = "kebab-case")]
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
    #[serde(default)]
    pub array_expand: LiteralExpand,
    #[serde(default)]
    pub arrow_parens: ArrowParens,
    #[serde(default)]
    pub blank_lines: BlankLines,
    #[serde(default = "default_true")]
    pub blank_lines_around_blocks: bool,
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
    pub quote_style: QuoteStyle,
    #[serde(default = "default_true")]
    pub remove_unused_imports: bool,
    #[serde(default)]
    pub semicolons: Semicolons,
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
            arrow_parens: ArrowParens::Always,
            blank_lines: BlankLines::Collapse,
            blank_lines_around_blocks: true,
            brace_spacing: true,
            brace_style: BraceStyle::SameLine,
            final_newline: true,
            indent_style: IndentStyle::Spaces,
            indent_width: 4,
            imports_sort: true,
            line_width: 80,
            object_expand: LiteralExpand::Simple,
            quote_style: QuoteStyle::Double,
            remove_unused_imports: true,
            semicolons: Semicolons::Always,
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
