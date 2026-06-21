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
