//! Rewrites a pattern from the syntax the native engine reads to the one a
//! browser reads, keeping what it matches.

/// `\w` counts every Unicode letter, mark and digit, as it does natively.
const WORD: &str = r"\p{Alphabetic}\p{M}\p{Nd}\p{Pc}\p{Join_Control}";

const POSIX_CLASSES: &[(&str, &str)] = &[
    ("alnum", "0-9A-Za-z"),
    ("alpha", "A-Za-z"),
    ("ascii", r"\x00-\x7F"),
    ("blank", r"\t "),
    ("cntrl", r"\x00-\x1F\x7F"),
    ("digit", "0-9"),
    ("graph", "!-~"),
    ("lower", "a-z"),
    ("print", " -~"),
    ("punct", r"!-\/:-@\[-`\{-~"),
    ("space", r"\t\n\v\f\r "),
    ("upper", "A-Z"),
    ("word", "0-9A-Za-z_"),
    ("xdigit", "0-9A-Fa-f"),
];

/// The pattern and the flags for JavaScript, or the part of the pattern it has
/// no counterpart for.
pub(super) fn translate(pattern: &str, flags: &str) -> Result<(String, String), String> {
    let characters = pattern.chars().collect::<Vec<_>>();
    let mut output = String::with_capacity(pattern.len() + 8);
    let mut translated_flags = String::from("u");
    for flag in flags.chars().filter(|flag| matches!(flag, 'i' | 'm' | 's')) {
        translated_flags.push(flag);
    }
    let mut free_spacing = flags.contains('x');
    let mut in_class = 0usize;
    let mut position = 0;
    while let Some(character) = characters.get(position).copied() {
        position += 1;
        match character {
            '\\' => {
                let Some(escaped) = characters.get(position).copied() else {
                    return Err("\\".to_string());
                };
                position += 1;
                translate_escape(
                    escaped,
                    &characters,
                    &mut position,
                    in_class > 0,
                    &mut output,
                )?;
            }
            '[' if in_class > 0 => {
                let rest = characters[position..].iter().collect::<String>();
                let class = rest
                    .strip_prefix(':')
                    .and_then(|rest| rest.split_once(":]"))
                    .and_then(|(name, _)| {
                        POSIX_CLASSES
                            .iter()
                            .find(|(candidate, _)| *candidate == name)
                    });
                let Some((name, members)) = class else {
                    return Err("[".to_string() + &rest);
                };
                output.push_str(members);
                position += name.len() + 3;
            }
            '[' => {
                in_class = 1;
                output.push('[');
                if characters.get(position) == Some(&'^') {
                    output.push('^');
                    position += 1;
                }
                if characters.get(position) == Some(&']') {
                    output.push_str("\\]");
                    position += 1;
                }
            }
            ']' if in_class > 0 => {
                in_class = 0;
                output.push(']');
            }
            '&' | '~' | '-'
                if in_class > 0
                    && characters.get(position) == Some(&character)
                    && character != '-' =>
            {
                return Err(format!("{character}{character}"));
            }
            _ if in_class > 0 => {
                if matches!(character, '(' | ')' | '{' | '}' | '/' | '|') {
                    output.push('\\');
                }
                output.push(character);
            }
            '(' if characters.get(position) == Some(&'?') => {
                let rest = characters[position + 1..].iter().collect::<String>();
                if rest.starts_with(':') {
                    output.push_str("(?:");
                    position += 2;
                } else if rest.starts_with("P<") {
                    output.push_str("(?<");
                    position += 3;
                } else if rest.starts_with('<') {
                    output.push_str("(?<");
                    position += 2;
                } else if let Some((leading, _)) = rest.split_once(')')
                    && output.is_empty()
                    && leading
                        .chars()
                        .all(|flag| matches!(flag, 'i' | 'm' | 's' | 'x' | 'u'))
                {
                    for flag in leading.chars() {
                        match flag {
                            'x' => free_spacing = true,
                            'u' => {}
                            flag if translated_flags.contains(flag) => {}
                            flag => translated_flags.push(flag),
                        }
                    }
                    position += leading.len() + 2;
                } else {
                    return Err(format!(
                        "(?{}",
                        rest.split([')', ':']).next().unwrap_or_default()
                    ));
                }
            }
            '#' if free_spacing => {
                while characters
                    .get(position)
                    .is_some_and(|character| *character != '\n')
                {
                    position += 1;
                }
            }
            _ if free_spacing && character.is_whitespace() => {}
            '{' | '}' | ']' => {
                let counts = character == '{'
                    && characters[position..]
                        .iter()
                        .take_while(|character| **character != '}')
                        .all(|character| character.is_ascii_digit() || *character == ',')
                    && characters.get(position).is_some_and(char::is_ascii_digit);
                if counts {
                    output.push('{');
                    while let Some(character) = characters.get(position).copied() {
                        position += 1;
                        output.push(character);
                        if character == '}' {
                            break;
                        }
                    }
                } else {
                    output.push('\\');
                    output.push(character);
                }
            }
            '/' => output.push_str("\\/"),
            _ => output.push(character),
        }
    }
    Ok((output, translated_flags))
}

fn translate_escape(
    escaped: char,
    characters: &[char],
    position: &mut usize,
    in_class: bool,
    output: &mut String,
) -> Result<(), String> {
    match escaped {
        'd' => output.push_str(r"\p{Nd}"),
        'D' => output.push_str(r"\P{Nd}"),
        'w' if in_class => output.push_str(WORD),
        'w' => {
            output.push('[');
            output.push_str(WORD);
            output.push(']');
        }
        'W' if !in_class => {
            output.push_str("[^");
            output.push_str(WORD);
            output.push(']');
        }
        'A' if !in_class => output.push_str(r"(?<![\s\S])"),
        'z' if !in_class => output.push_str(r"(?![\s\S])"),
        'a' => output.push_str(r"\x07"),
        'p' | 'P' if characters.get(*position) != Some(&'{') => {
            let Some(class) = characters.get(*position) else {
                return Err(format!("\\{escaped}"));
            };
            *position += 1;
            output.push_str(&format!("\\{escaped}{{{class}}}"));
        }
        'x' if characters.get(*position) == Some(&'{') => output.push_str("\\u"),
        'U' => return Err("\\U".to_string()),
        'W' => return Err("\\W".to_string()),
        'b' | 'B' if !in_class => {
            let word = format!("[{WORD}]");
            let edge = format!("(?:(?<={word})(?!{word})|(?<!{word})(?={word}))");
            if escaped == 'b' {
                output.push_str(&edge);
            } else {
                output.push_str(&format!("(?!{edge})"));
            }
        }
        'n' | 'r' | 't' | 'v' | 'f' | 's' | 'S' | 'p' | 'P' | 'x' | 'u' => {
            output.push('\\');
            output.push(escaped);
        }
        '^' | '$' | '\\' | '.' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|'
        | '/' => {
            output.push('\\');
            output.push(escaped);
        }
        '-' if in_class => output.push_str(r"\-"),
        escaped if escaped.is_ascii_alphanumeric() => return Err(format!("\\{escaped}")),
        escaped => output.push(escaped),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::translate;

    fn pattern(source: &str) -> String {
        translate(source, "").unwrap().0
    }

    #[test]
    fn classes_stay_unicode_aware() {
        assert_eq!(pattern(r"\d+"), r"\p{Nd}+");
        assert_eq!(
            pattern(r"[\w.-]"),
            r"[\p{Alphabetic}\p{M}\p{Nd}\p{Pc}\p{Join_Control}.-]"
        );
        assert_eq!(pattern("[[:alpha:]_]"), "[A-Za-z_]");
    }

    #[test]
    fn needless_escapes_and_literal_braces_are_valid_in_a_browser() {
        assert_eq!(pattern(r#"\-\"\@"#), "-\"@");
        assert_eq!(pattern("{{name}}"), r"\{\{name\}\}");
        assert_eq!(pattern("a{2,3}"), "a{2,3}");
        assert_eq!(pattern("[](]"), r"[\]\(]");
    }

    #[test]
    fn groups_and_flags_are_rewritten() {
        assert_eq!(pattern("(?P<year>a)(?:b)"), "(?<year>a)(?:b)");
        assert_eq!(
            translate("(?i)a b # note\n c", "x").unwrap(),
            ("abc".to_string(), "ui".to_string())
        );
    }

    #[test]
    fn what_a_browser_cannot_express_is_named() {
        assert_eq!(translate("a(?i:b)", "").unwrap_err(), "(?i");
        assert_eq!(translate("[a&&b]", "").unwrap_err(), "&&");
    }
}
