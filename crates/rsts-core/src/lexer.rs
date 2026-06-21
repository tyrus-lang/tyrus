use logos::Logos;

fn decode_quoted_string(source: &str) -> String {
    let mut decoded = String::new();
    let mut chars = source[1..source.len() - 1].chars();
    while let Some(character) = chars.next() {
        if character != '\\' {
            decoded.push(character);
            continue;
        }
        match chars.next() {
            Some('n') => decoded.push('\n'),
            Some('r') => decoded.push('\r'),
            Some('t') => decoded.push('\t'),
            Some('0') => decoded.push('\0'),
            Some('\\') => decoded.push('\\'),
            Some('\'') => decoded.push('\''),
            Some('"') => decoded.push('"'),
            Some(other) => {
                decoded.push('\\');
                decoded.push(other);
            }
            None => decoded.push('\\'),
        }
    }
    decoded
}

/// All tokens recognized by the rsts lexer.
/// Keywords are matched before the generic Ident rule.
#[derive(Logos, Debug, PartialEq, Clone)]
pub enum Token {
    // ── Keywords ────────────────────────────────────────────────────────────
    #[token("const")]
    Const,

    #[token("let")]
    Let,

    #[token("if")]
    If,

    #[token("else")]
    Else,

    #[token("return")]
    Return,

    #[token("while")]
    While,

    #[token("for")]
    For,

    #[token("import")]
    Import,

    #[token("export")]
    Export,

    #[token("interface")]
    Interface,

    #[token("from")]
    From,

    #[token("as")]
    As,

    #[token("extends")]
    Extends,

    #[token("null")]
    Null,

    // ── Types ────────────────────────────────────────────────────────────────
    #[token("i32")]
    TyI32,

    #[token("i64")]
    TyI64,

    #[token("f32")]
    TyF32,

    #[token("f64")]
    TyF64,

    #[token("bool")]
    TyBool,

    #[token("string")]
    TyString,

    #[token("void")]
    TyVoid,

    // ── Literals ─────────────────────────────────────────────────────────────
    #[regex(r#""([^"\\]|\\.)*""#, |lex| decode_quoted_string(lex.slice()))]
    #[regex(r"'([^'\\]|\\.)*'", |lex| decode_quoted_string(lex.slice()))]
    StringLit(String),

    #[regex(r"`([^`\\]|\\.)*`", |lex| {
        let s = lex.slice();
        s[1..s.len()-1].to_string()
    })]
    TemplateLit(String),

    #[regex(r"[0-9]+\.[0-9]+", |lex| lex.slice().parse::<f64>().unwrap_or(0.0))]
    FloatLit(f64),

    #[regex(r"[0-9]+", |lex| lex.slice().parse::<i64>().unwrap_or(0))]
    IntLit(i64),

    #[token("true")]
    True,

    #[token("false")]
    False,

    // ── Identifiers ──────────────────────────────────────────────────────────
    #[regex(r"[a-zA-Z_][a-zA-Z0-9_]*", |lex| lex.slice().to_string())]
    Ident(String),

    // ── Operators ────────────────────────────────────────────────────────────
    #[token("===")]
    EqEqEq,

    #[token("!==")]
    NotEqEq,

    #[token("=>")]
    Arrow,

    #[token("=")]
    Eq,

    #[token("+=")]
    PlusEq,

    #[token("-=")]
    MinusEq,

    #[token("*=")]
    StarEq,

    #[token("/=")]
    SlashEq,

    #[token("%=")]
    PercentEq,

    #[token("**=")]
    PowerEq,

    #[token("&&=")]
    AndEq,

    #[token("||=")]
    OrEq,

    #[token("??=")]
    NullCoalesceEq,

    #[token("**")]
    Power,

    #[token("+")]
    Plus,

    #[token("-")]
    Minus,

    #[token("*")]
    Star,

    #[token("/")]
    Slash,

    #[token("%")]
    Percent,

    #[token(">=")]
    Gte,

    #[token("<=")]
    Lte,

    #[token(">")]
    Gt,

    #[token("<")]
    Lt,

    #[token("&&")]
    And,

    #[token("||")]
    Or,

    #[token("!")]
    Bang,

    // ── Borrow / reference ───────────────────────────────────────────────────
    #[token("&")]
    Ampersand,

    // ── Punctuation ──────────────────────────────────────────────────────────
    #[token(".")]
    Dot,

    #[token("?.")]
    OptChain,

    #[token("??")]
    NullCoalesce,

    #[token("?")]
    Question,

    #[token(":")]
    Colon,

    #[token(",")]
    Comma,

    #[token(";")]
    Semicolon,

    #[token("(")]
    LParen,

    #[token(")")]
    RParen,

    #[token("{")]
    LBrace,

    #[token("}")]
    RBrace,

    #[token("[")]
    LBracket,

    #[token("]")]
    RBracket,

    // ── Skipped ──────────────────────────────────────────────────────────────
    #[regex(r"//[^\n]*", logos::skip)]
    LineComment,

    #[regex(r"/\*[^*]*\*+(?:[^/*][^*]*\*+)*/", logos::skip)]
    BlockComment,

    #[regex(r"[ \t\n\r]+", logos::skip)]
    Whitespace,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_single_and_double_quoted_strings() {
        let source = r#""It's rsts" 'She said "hello"'"#;
        let tokens = Token::lexer(source).collect::<Result<Vec<_>, _>>().unwrap();
        assert_eq!(
            tokens,
            vec![
                Token::StringLit("It's rsts".to_string()),
                Token::StringLit("She said \"hello\"".to_string()),
            ]
        );
    }

    #[test]
    fn tokenizes_logical_assignment_operators() {
        let tokens = Token::lexer("&&= ||= ??=")
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(
            tokens,
            vec![Token::AndEq, Token::OrEq, Token::NullCoalesceEq]
        );
    }

    #[test]
    fn tokenizes_array_delimiters() {
        let tokens = Token::lexer("string[] [\"GET\"]")
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(
            tokens,
            vec![
                Token::TyString,
                Token::LBracket,
                Token::RBracket,
                Token::LBracket,
                Token::StringLit("GET".to_string()),
                Token::RBracket,
            ]
        );
    }

    #[test]
    fn decodes_escaped_delimiters_and_control_characters() {
        let source = r#""She said \"hello\"\n" 'It\'s rsts\t!'"#;
        let tokens = Token::lexer(source).collect::<Result<Vec<_>, _>>().unwrap();
        assert_eq!(
            tokens,
            vec![
                Token::StringLit("She said \"hello\"\n".to_string()),
                Token::StringLit("It's rsts\t!".to_string()),
            ]
        );
    }
}
