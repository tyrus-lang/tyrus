//! Single source of truth for reserved words that may not be used as
//! declaration identifiers.
//!
//! tyrus reserves every language keyword so it cannot shadow a construct of the
//! language. Two kinds are distinguished, both reported under the stable
//! diagnostic code `E0003`:
//!
//! - [`ReservedKind::Active`]: a keyword already implemented and lexed to a
//!   dedicated token (for example `const`, `interface`, `type`).
//! - [`ReservedKind::Future`]: a word reserved for a future language feature
//!   that currently lexes as a plain identifier (for example `class`,
//!   `public`).
//!
//! See `__roadmap__/keywords.md` for the full plan.

/// Classification of a reserved word encountered in identifier position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReservedKind {
    /// Keyword already implemented and used by the compiler.
    Active,
    /// Reserved for a future language feature; not yet implemented.
    Future,
}

/// Lexemes of keywords already active in the language. Each of these lexes to a
/// dedicated (non-identifier) token, so using one as a declaration name is
/// already rejected by the parser; the classification here lets the diagnostic
/// use the correct wording. Kept in alphabetical order; the `active_keywords_lex_to_tokens`
/// test guards against drift from the lexer.
pub const ACTIVE_KEYWORDS: &[&str] = &[
    "and",
    "as",
    "async",
    "await",
    "boolean",
    "break",
    "case",
    "catch",
    "char",
    "const",
    "continue",
    "default",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "f128",
    "f32",
    "f64",
    "false",
    "finally",
    "for",
    "from",
    "function",
    "i128",
    "i16",
    "i32",
    "i64",
    "i8",
    "if",
    "import",
    "in",
    "interface",
    "isize",
    "let",
    "match",
    "never",
    "new",
    "not",
    "null",
    "of",
    "or",
    "readonly",
    "return",
    "string",
    "switch",
    "throw",
    "throws",
    "true",
    "try",
    "type",
    "typeof",
    "u128",
    "u16",
    "u32",
    "u64",
    "u8",
    "unknown",
    "usize",
    "void",
    "while",
];

/// The subset of [`ACTIVE_KEYWORDS`] that are primitive type names, kept so
/// editor artifacts can color types differently from control keywords. Kept in
/// alphabetical order; a test checks it is a subset of `ACTIVE_KEYWORDS`.
pub const PRIMITIVE_TYPES: &[&str] = &[
    "boolean", "char", "f128", "f32", "f64", "i128", "i16", "i32", "i64", "i8", "isize", "never",
    "string", "u128", "u16", "u32", "u64", "u8", "unknown", "usize", "void",
];

/// The active keywords that are value literals rather than control keywords or
/// types (`true`, `false`, `null`), so editors can color them as constants.
pub const LITERAL_KEYWORDS: &[&str] = &["false", "null", "true"];

/// Words reserved for future language features. They currently lex as plain
/// identifiers, so they must be rejected explicitly in declaration positions.
/// Kept in alphabetical order; the `future_keywords_lex_to_idents` test guards
/// against a word here silently becoming an active token.
///
/// This list holds only words that are, or are planned to be, tyrus language
/// keywords. TypeScript type names that tyrus deliberately does not have
/// (`number`, `any`, `object`, `symbol`, `bigint`, `undefined`) are NOT
/// reserved: tyrus uses `i32`/`f64`, `unknown`, records and `null`/`T?` instead,
/// so those words are ordinary identifiers here.
pub const RESERVED_FUTURE: &[&str] = &[
    "abstract",
    "asserts",
    "class",
    "constructor",
    "debugger",
    "declare",
    "delete",
    "get",
    "implements",
    "infer",
    "instanceof",
    "intrinsic",
    "is",
    "keyof",
    "module",
    "namespace",
    "out",
    "override",
    "package",
    "private",
    "protected",
    "public",
    "require",
    "satisfies",
    "set",
    "static",
    "super",
    "this",
    "unique",
    "var",
    "when",
    "with",
    "yield",
];

/// Classifies `name` as a reserved word, if it is one. Returns `None` for names
/// that are free to use as identifiers.
pub fn reserved_kind(name: &str) -> Option<ReservedKind> {
    if ACTIVE_KEYWORDS.contains(&name) {
        Some(ReservedKind::Active)
    } else if RESERVED_FUTURE.contains(&name) {
        Some(ReservedKind::Future)
    } else {
        None
    }
}

/// Whether `name` is reserved for a future language feature and therefore not
/// usable as a declaration identifier even though it currently lexes as an
/// identifier.
pub fn is_reserved_future(name: &str) -> bool {
    RESERVED_FUTURE.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::{lex, Token};

    fn is_sorted(list: &[&str]) -> bool {
        list.windows(2).all(|pair| pair[0] < pair[1])
    }

    #[test]
    fn lists_are_sorted_and_deduplicated() {
        assert!(is_sorted(ACTIVE_KEYWORDS), "ACTIVE_KEYWORDS must be sorted");
        assert!(is_sorted(RESERVED_FUTURE), "RESERVED_FUTURE must be sorted");
    }

    #[test]
    fn lists_do_not_overlap() {
        for word in RESERVED_FUTURE {
            assert!(
                !ACTIVE_KEYWORDS.contains(word),
                "`{word}` is listed as both active and future-reserved"
            );
        }
    }

    #[test]
    fn primitive_types_and_literals_are_active_and_sorted() {
        assert!(is_sorted(PRIMITIVE_TYPES), "PRIMITIVE_TYPES must be sorted");
        assert!(
            is_sorted(LITERAL_KEYWORDS),
            "LITERAL_KEYWORDS must be sorted"
        );
        for word in PRIMITIVE_TYPES.iter().chain(LITERAL_KEYWORDS) {
            assert!(
                ACTIVE_KEYWORDS.contains(word),
                "`{word}` must also be in ACTIVE_KEYWORDS"
            );
        }
    }

    #[test]
    fn active_keywords_lex_to_tokens() {
        for word in ACTIVE_KEYWORDS {
            let tokens = lex(word).expect("keyword should lex");
            assert_eq!(tokens.len(), 1, "`{word}` should lex to a single token");
            assert!(
                !matches!(tokens[0], Token::Ident(_)),
                "`{word}` is listed as active but lexes as an identifier"
            );
        }
    }

    #[test]
    fn future_keywords_lex_to_idents() {
        for word in RESERVED_FUTURE {
            let tokens = lex(word).expect("word should lex");
            assert_eq!(tokens.len(), 1, "`{word}` should lex to a single token");
            assert!(
                matches!(&tokens[0], Token::Ident(name) if name == word),
                "`{word}` is listed as future-reserved but already lexes to a keyword token"
            );
        }
    }

    #[test]
    fn classification_matches_lists() {
        assert_eq!(reserved_kind("const"), Some(ReservedKind::Active));
        assert_eq!(reserved_kind("and"), Some(ReservedKind::Active));
        assert_eq!(reserved_kind("class"), Some(ReservedKind::Future));
        assert_eq!(reserved_kind("myVariable"), None);
        assert!(is_reserved_future("class"));
        assert!(!is_reserved_future("const"));
        assert!(!is_reserved_future("and"));
    }
}
