use std::fmt;

use super::Token;

/// How an error message names a token: a piece of the language as it is
/// written, and a piece of the program by what it is.
impl fmt::Display for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let written = match self {
            Token::Ident(name) => return write!(formatter, "`{name}`"),
            Token::IntLit(value) => return write!(formatter, "the number `{value}`"),
            Token::TypedIntLit((value, ty)) => {
                return write!(formatter, "the number `{value}{ty}`");
            }
            Token::TypedUIntLit((value, ty)) => {
                return write!(formatter, "the number `{value}{ty}`");
            }
            Token::IntOverflowLit(text) => return write!(formatter, "the number `{text}`"),
            Token::DecimalLit(value) => return write!(formatter, "the number `{}d`", value.text()),
            Token::FloatLit(value) => return write!(formatter, "the number `{}`", value.text()),
            Token::TypedFloatLit((value, ty)) => {
                return write!(formatter, "the number `{}{ty}`", value.text());
            }
            Token::SpecialFloatLit(value) => return write!(formatter, "`{}`", value.text()),
            Token::FloatOverflowLit => return formatter.write_str("a number"),
            Token::Unrecognized(text) => return write!(formatter, "`{text}`"),
            Token::StringLit(_) => return formatter.write_str("a string"),
            Token::TemplateLit(_) => return formatter.write_str("a template"),
            Token::RegexLit(_) => return formatter.write_str("a regular expression"),
            Token::LineComment | Token::BlockComment => return formatter.write_str("a comment"),
            Token::Whitespace => return formatter.write_str("a space"),
            Token::Const => "const",
            Token::Comptime => "comptime",
            Token::Let => "let",
            Token::If => "if",
            Token::Else => "else",
            Token::Return => "return",
            Token::While => "while",
            Token::Loop => "loop",
            Token::For => "for",
            Token::Of => "of",
            Token::OnFail => "onfail",
            Token::In => "in",
            Token::Is => "is",
            Token::Break => "break",
            Token::Continue => "continue",
            Token::Defer => "defer",
            Token::ErrDefer => "errdefer",
            Token::Do => "do",
            Token::Switch => "switch",
            Token::Throw => "throw",
            Token::Throws => "throws",
            Token::Try => "try",
            Token::Catch => "catch",
            Token::Finally => "finally",
            Token::Function => "function",
            Token::Validator => "validator",
            Token::Async => "async",
            Token::Await => "await",
            Token::Typeof => "typeof",
            Token::Case => "case",
            Token::Default => "default",
            Token::Match => "match",
            Token::Import => "import",
            Token::Export => "export",
            Token::Protect => "protect",
            Token::Interface => "interface",
            Token::At => "at",
            Token::Enum => "enum",
            Token::Type => "type",
            Token::From => "from",
            Token::As => "as",
            Token::Extends => "extends",
            Token::Null => "null",
            Token::None => "None",
            Token::TyI8 => "i8",
            Token::TyI16 => "i16",
            Token::TyI32 => "i32",
            Token::TyI64 => "i64",
            Token::TyI128 => "i128",
            Token::TyIsize => "isize",
            Token::TyU8 => "u8",
            Token::TyU16 => "u16",
            Token::TyU32 => "u32",
            Token::TyU64 => "u64",
            Token::TyU128 => "u128",
            Token::TyUsize => "usize",
            Token::TyF32 => "f32",
            Token::TyF64 => "f64",
            Token::TyF128 => "f128",
            Token::TyDecimal => "decimal",
            Token::TyChar => "char",
            Token::TyBool => "boolean",
            Token::TyString => "string",
            Token::TyVoid => "void",
            Token::TyUnknown => "unknown",
            Token::TyNever => "never",
            Token::Readonly => "readonly",
            Token::True => "true",
            Token::False => "false",
            Token::EqEqEq => "===",
            Token::NotEqEq => "!==",
            Token::Arrow => "=>",
            Token::Eq => "=",
            Token::PlusEq => "+=",
            Token::MinusEq => "-=",
            Token::StarEq => "*=",
            Token::SlashEq => "/=",
            Token::PercentEq => "%=",
            Token::PowerEq => "**=",
            Token::AndEq => "&&=",
            Token::OrEq => "||=",
            Token::NullCoalesceEq => "??=",
            Token::AmpersandEq => "&=",
            Token::PipeEq => "|=",
            Token::PipeOperator => "|>",
            Token::CaretEq => "^=",
            Token::ShlEq => "<<=",
            Token::ShrEq => ">>=",
            Token::UShrEq => ">>>=",
            Token::Power => "**",
            Token::PlusPlus => "++",
            Token::MinusMinus => "--",
            Token::Plus => "+",
            Token::Minus => "-",
            Token::Star => "*",
            Token::Slash => "/",
            Token::Percent => "%",
            Token::Gte => ">=",
            Token::Lte => "<=",
            Token::Gt => ">",
            Token::Lt => "<",
            Token::And => "&&",
            Token::Or => "||",
            Token::Bang => "!",
            Token::Ampersand => "&",
            Token::Pipe => "|",
            Token::Caret => "^",
            Token::Tilde => "~",
            Token::Shl => "<<",
            Token::Shr => ">>",
            Token::UShr => ">>>",
            Token::Ellipsis => "...",
            Token::DotDotEq => "..=",
            Token::DotDot => "..",
            Token::Dot => ".",
            Token::OptChain => "?.",
            Token::NullCoalesce => "??",
            Token::Question => "?",
            Token::AtSign => "@",
            Token::Colon => ":",
            Token::Comma => ",",
            Token::Semicolon => ";",
            Token::LParen => "(",
            Token::RParen => ")",
            Token::LBrace => "{",
            Token::RBrace => "}",
            Token::LBracket => "[",
            Token::RBracket => "]",
        };
        write!(formatter, "`{written}`")
    }
}

#[cfg(test)]
mod tests {
    use crate::lexer::lex;

    #[test]
    fn a_token_is_shown_as_it_is_written() {
        let shown = |source: &str| lex(source).unwrap()[0].to_string();
        for written in ["===", "(", ";", "const", "string", "..=", "name"] {
            assert_eq!(shown(written), format!("`{written}`"));
        }
        assert_eq!(shown("42"), "the number `42`");
        assert_eq!(shown("7u8"), "the number `7u8`");
        assert_eq!(shown("1.5"), "the number `1.5`");
        assert_eq!(shown("\"text\""), "a string");
    }
}
