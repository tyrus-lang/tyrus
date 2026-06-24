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
fn tokenizes_full_numeric_type_set() {
    let tokens = Token::lexer("i32 i64 i128 u32 u64 u128 f32 f64 f128")
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(
        tokens,
        vec![
            Token::TyI32,
            Token::TyI64,
            Token::TyI128,
            Token::TyU32,
            Token::TyU64,
            Token::TyU128,
            Token::TyF32,
            Token::TyF64,
            Token::TyF128,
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
