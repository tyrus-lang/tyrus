use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug)]
pub(super) struct ComponentStyle {
    pub(super) scope_id: String,
    pub(super) css: String,
}

pub(super) fn discover_component_styles(
    project_dir: &Path,
) -> Result<HashMap<String, ComponentStyle>, String> {
    let src_dir = project_dir.join("src");
    let mut styles = HashMap::new();
    if src_dir.is_dir() {
        collect_css_recursive(project_dir, &src_dir, &mut styles)?;
    }
    Ok(styles)
}

fn collect_css_recursive(
    project_dir: &Path,
    directory: &Path,
    styles: &mut HashMap<String, ComponentStyle>,
) -> Result<(), String> {
    let entries = std::fs::read_dir(directory).map_err(|error| {
        format!(
            "error: could not read web source directory `{}`: {error}",
            directory.display()
        )
    })?;
    let mut entries = entries
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("error: could not read a web source entry: {error}"))?;
    entries.sort();

    for path in entries {
        if path.is_dir() {
            collect_css_recursive(project_dir, &path, styles)?;
            continue;
        }
        if path.extension().and_then(|extension| extension.to_str()) != Some("css") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("");
        if stem == "style" || stem == "app" || stem.is_empty() {
            continue;
        }
        let tyr_sibling = path.with_extension("tyr");
        if !tyr_sibling.is_file() {
            continue;
        }

        let module_path = normalized_project_path(project_dir, &tyr_sibling)?;
        let css_path = normalized_project_path(project_dir, &path)?;
        let raw_css = std::fs::read_to_string(&path)
            .map_err(|error| format!("error: could not read `{css_path}`: {error}"))?;
        let scope_id = component_scope_id(&module_path);
        let css = scope_component_css(&raw_css, &scope_id)
            .map_err(|error| format!("error: invalid scoped stylesheet `{css_path}`: {error}"))?;
        styles.insert(module_path, ComponentStyle { scope_id, css });
    }
    Ok(())
}

fn normalized_project_path(project_dir: &Path, path: &Path) -> Result<String, String> {
    let relative = path.strip_prefix(project_dir).map_err(|_| {
        format!(
            "internal: web source path `{}` is outside project `{}`",
            path.display(),
            project_dir.display()
        )
    })?;
    relative
        .to_str()
        .map(|path| path.replace('\\', "/"))
        .ok_or_else(|| {
            format!(
                "error: non-UTF-8 source path `{}` cannot define a scoped component stylesheet",
                path.display()
            )
        })
}

fn component_scope_id(module_path: &str) -> String {
    let mut id = String::from("tyr-");
    for byte in module_path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.') {
            id.push(char::from(byte));
        } else {
            id.push('%');
            id.push(hex_digit(byte >> 4));
            id.push(hex_digit(byte & 0x0f));
        }
    }
    id
}

fn hex_digit(value: u8) -> char {
    match value {
        0..=9 => char::from(b'0' + value),
        _ => char::from(b'A' + value - 10),
    }
}

fn scope_component_css(css: &str, scope_id: &str) -> Result<String, String> {
    let mut parser = CssScopeParser::new(css, scope_id);
    parser.parse_rule_list()
}

struct CssScopeParser<'a> {
    source: &'a str,
    scope_id: &'a str,
    cursor: usize,
}

impl<'a> CssScopeParser<'a> {
    fn new(source: &'a str, scope_id: &'a str) -> Self {
        Self {
            source,
            scope_id,
            cursor: 0,
        }
    }

    fn parse_rule_list(&mut self) -> Result<String, String> {
        let mut output = String::new();
        while self.cursor < self.source.len() {
            self.copy_trivia(&mut output)?;
            if self.cursor == self.source.len() {
                break;
            }
            let (boundary, delimiter) = self.find_boundary(self.cursor)?;
            let prelude = &self.source[self.cursor..boundary];
            match delimiter {
                b';' => {
                    if !is_supported_statement_at_rule(prelude) {
                        return Err(format!(
                            "unsupported statement at-rule near `{}`; use the global stylesheet for imports, namespaces, and charset declarations",
                            excerpt(prelude)
                        ));
                    }
                    output.push_str(prelude);
                    output.push(';');
                    self.cursor = boundary + 1;
                }
                b'{' => {
                    let (body_end, after_block) = self.find_block_end(boundary)?;
                    let body = &self.source[boundary + 1..body_end];
                    if is_group_at_rule(prelude) {
                        let mut nested = CssScopeParser::new(body, self.scope_id);
                        let scoped_body = nested.parse_rule_list()?;
                        output.push_str(prelude);
                        output.push('{');
                        output.push_str(&scoped_body);
                        output.push('}');
                    } else if is_keyframes_at_rule(prelude) || is_declaration_at_rule(prelude) {
                        output.push_str(prelude);
                        output.push('{');
                        output.push_str(body);
                        output.push('}');
                    } else if prelude.trim_start().starts_with('@') {
                        return Err(format!(
                            "unsupported at-rule `{}`; use a supported CSS rule or keep it in a global stylesheet",
                            at_rule_name(prelude).unwrap_or("unknown")
                        ));
                    } else {
                        validate_declaration_block(body)?;
                        let selectors = split_selector_list(prelude)?;
                        for (index, selector) in selectors.iter().enumerate() {
                            if index != 0 {
                                output.push_str(", ");
                            }
                            let selector = selector.trim();
                            if selector.is_empty() {
                                return Err(
                                    "selector lists cannot contain an empty selector".into()
                                );
                            }
                            if is_global_selector(selector) {
                                return Err(format!(
                                    "global selector `{}` is not supported in a component stylesheet; move it to the global `style.css`",
                                    excerpt(selector)
                                ));
                            }
                            let prefix = format!("[data-tyr=\"{}\"]", self.scope_id);
                            output.push_str(&prefix);
                            if !selector.starts_with(':') {
                                output.push(' ');
                                output.push_str(selector);
                                output.push_str(", ");
                                output.push_str(&prefix);
                            }
                            output.push_str(selector);
                        }
                        output.push('{');
                        output.push_str(body);
                        output.push('}');
                    }
                    self.cursor = after_block;
                }
                b'}' => return Err("unexpected closing brace".into()),
                _ => unreachable!(),
            }
        }
        Ok(output)
    }

    fn copy_trivia(&mut self, output: &mut String) -> Result<(), String> {
        loop {
            let bytes = self.source.as_bytes();
            if self.cursor >= bytes.len() {
                return Ok(());
            }
            if bytes[self.cursor].is_ascii_whitespace() {
                let start = self.cursor;
                while self.cursor < bytes.len() && bytes[self.cursor].is_ascii_whitespace() {
                    self.cursor += 1;
                }
                output.push_str(&self.source[start..self.cursor]);
                continue;
            }
            if bytes[self.cursor..].starts_with(b"/*") {
                let start = self.cursor;
                self.cursor += 2;
                let Some(end) = self.source[self.cursor..].find("*/") else {
                    return Err("unterminated CSS comment".into());
                };
                self.cursor += end + 2;
                output.push_str(&self.source[start..self.cursor]);
                continue;
            }
            return Ok(());
        }
    }

    fn find_boundary(&self, start: usize) -> Result<(usize, u8), String> {
        let bytes = self.source.as_bytes();
        let mut cursor = start;
        let mut quote = None;
        let mut parentheses = 0_u32;
        let mut brackets = 0_u32;
        while cursor < bytes.len() {
            let byte = bytes[cursor];
            if let Some(delimiter) = quote {
                if byte == b'\\' {
                    cursor = (cursor + 2).min(bytes.len());
                    continue;
                }
                if byte == delimiter {
                    quote = None;
                }
                cursor += 1;
                continue;
            }
            if bytes[cursor..].starts_with(b"/*") {
                cursor = skip_comment(self.source, cursor)?;
                continue;
            }
            match byte {
                b'\'' | b'"' => quote = Some(byte),
                b'(' => parentheses += 1,
                b')' if parentheses == 0 => {
                    return Err("unmatched `)` in CSS rule prelude".into());
                }
                b')' => parentheses -= 1,
                b'[' => brackets += 1,
                b']' if brackets == 0 => {
                    return Err("unmatched `]` in CSS rule prelude".into());
                }
                b']' => brackets -= 1,
                b'{' | b';' if parentheses == 0 && brackets == 0 => {
                    return Ok((cursor, byte));
                }
                b'}' if parentheses == 0 && brackets == 0 => return Ok((cursor, byte)),
                b'\\' => cursor = (cursor + 2).min(bytes.len()),
                _ => {}
            }
            cursor += 1;
        }
        if quote.is_some() || parentheses != 0 || brackets != 0 {
            return Err("unbalanced string, function, or attribute in CSS rule prelude".into());
        }
        Err(format!(
            "CSS rule has no block or terminator near `{}`",
            excerpt(&self.source[start..])
        ))
    }

    fn find_block_end(&self, open: usize) -> Result<(usize, usize), String> {
        let bytes = self.source.as_bytes();
        let mut cursor = open + 1;
        let mut depth = 1_u32;
        let mut quote = None;
        while cursor < bytes.len() {
            let byte = bytes[cursor];
            if let Some(delimiter) = quote {
                if byte == b'\\' {
                    cursor = (cursor + 2).min(bytes.len());
                    continue;
                }
                if byte == delimiter {
                    quote = None;
                }
                cursor += 1;
                continue;
            }
            if bytes[cursor..].starts_with(b"/*") {
                cursor = skip_comment(self.source, cursor)?;
                continue;
            }
            match byte {
                b'\'' | b'"' => quote = Some(byte),
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok((cursor, cursor + 1));
                    }
                }
                b'\\' => cursor = (cursor + 2).min(bytes.len()),
                _ => {}
            }
            cursor += 1;
        }
        Err("unterminated CSS rule block".into())
    }
}

fn split_selector_list(selector_list: &str) -> Result<Vec<&str>, String> {
    let bytes = selector_list.as_bytes();
    let mut selectors = Vec::new();
    let mut start = 0;
    let mut cursor = 0;
    let mut parentheses = 0_u32;
    let mut brackets = 0_u32;
    let mut quote = None;
    while cursor < bytes.len() {
        let byte = bytes[cursor];
        if let Some(delimiter) = quote {
            if byte == b'\\' {
                cursor = (cursor + 2).min(bytes.len());
                continue;
            }
            if byte == delimiter {
                quote = None;
            }
            cursor += 1;
            continue;
        }
        if bytes[cursor..].starts_with(b"/*") {
            cursor = skip_comment(selector_list, cursor)?;
            continue;
        }
        match byte {
            b'\'' | b'"' => quote = Some(byte),
            b'(' => parentheses += 1,
            b')' => {
                if parentheses == 0 {
                    return Err("unmatched `)` in selector".into());
                }
                parentheses -= 1;
            }
            b'[' => brackets += 1,
            b']' => {
                if brackets == 0 {
                    return Err("unmatched `]` in selector".into());
                }
                brackets -= 1;
            }
            b',' if parentheses == 0 && brackets == 0 => {
                selectors.push(&selector_list[start..cursor]);
                start = cursor + 1;
            }
            b'\\' => cursor = (cursor + 2).min(bytes.len()),
            _ => {}
        }
        cursor += 1;
    }
    if quote.is_some() || parentheses != 0 || brackets != 0 {
        return Err("unbalanced string, function, or attribute selector".into());
    }
    selectors.push(&selector_list[start..]);
    Ok(selectors)
}

fn validate_declaration_block(block: &str) -> Result<(), String> {
    let bytes = block.as_bytes();
    let mut cursor = 0;
    let mut quote = None;
    let mut parentheses = 0_u32;
    let mut brackets = 0_u32;
    while cursor < bytes.len() {
        let byte = bytes[cursor];
        if let Some(delimiter) = quote {
            if byte == b'\\' {
                cursor = (cursor + 2).min(bytes.len());
                continue;
            }
            if byte == delimiter {
                quote = None;
            }
            cursor += 1;
            continue;
        }
        if bytes[cursor..].starts_with(b"/*") {
            cursor = skip_comment(block, cursor)?;
            continue;
        }
        match byte {
            b'\'' | b'"' => quote = Some(byte),
            b'(' => parentheses += 1,
            b')' if parentheses == 0 => {
                return Err("unmatched `)` in CSS declarations".into());
            }
            b')' => parentheses -= 1,
            b'[' => brackets += 1,
            b']' if brackets == 0 => {
                return Err("unmatched `]` in CSS declarations".into());
            }
            b']' => brackets -= 1,
            b'{' | b'}' if parentheses == 0 && brackets == 0 => {
                return Err(
                    "nested CSS rules and brace-valued declarations are unsupported in scoped stylesheets".into(),
                );
            }
            b'\\' => cursor = (cursor + 2).min(bytes.len()),
            _ => {}
        }
        cursor += 1;
    }
    if quote.is_some() || parentheses != 0 || brackets != 0 {
        return Err("unbalanced string, function, or attribute in CSS declarations".into());
    }
    Ok(())
}

fn skip_comment(source: &str, start: usize) -> Result<usize, String> {
    source[start + 2..]
        .find("*/")
        .map(|end| start + 2 + end + 2)
        .ok_or_else(|| "unterminated CSS comment".into())
}

fn at_rule_name(prelude: &str) -> Option<&str> {
    let prelude = prelude.trim_start();
    let name = prelude.strip_prefix('@')?;
    let end = name
        .find(|character: char| character.is_ascii_whitespace() || character == '(')
        .unwrap_or(name.len());
    Some(&name[..end])
}

fn is_supported_statement_at_rule(prelude: &str) -> bool {
    matches!(
        at_rule_name(prelude)
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("layer")
    )
}

fn is_global_selector(selector: &str) -> bool {
    let selector = selector.trim_start();
    ["html", "body", ":root"]
        .iter()
        .any(|global| selector_name_matches(selector, global))
}

fn selector_name_matches(selector: &str, name: &str) -> bool {
    selector.strip_prefix(name).is_some_and(|remaining| {
        remaining.is_empty()
            || remaining.chars().next().is_some_and(|character| {
                character.is_ascii_whitespace()
                    || matches!(character, '>' | '+' | '~' | '.' | '#' | ':' | '[')
            })
    })
}

fn is_group_at_rule(prelude: &str) -> bool {
    matches!(
        at_rule_name(prelude)
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("media" | "supports" | "container" | "layer" | "document" | "scope")
    )
}

fn is_keyframes_at_rule(prelude: &str) -> bool {
    matches!(
        at_rule_name(prelude)
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("keyframes" | "-webkit-keyframes" | "-moz-keyframes" | "-o-keyframes")
    )
}

fn is_declaration_at_rule(prelude: &str) -> bool {
    matches!(
        at_rule_name(prelude)
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some(
            "font-face"
                | "page"
                | "property"
                | "counter-style"
                | "font-palette-values"
                | "font-feature-values"
                | "viewport"
                | "-ms-viewport"
                | "starting-style"
        )
    )
}

fn excerpt(source: &str) -> String {
    source.trim().chars().take(48).collect()
}

#[cfg(test)]
mod tests {
    use super::{component_scope_id, discover_component_styles, scope_component_css};
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn scope_ids_are_stable_and_distinct_for_same_named_modules() {
        let first = component_scope_id("src/pages/admin/Header.tyr");
        let second = component_scope_id("src/components/Header.tyr");
        assert_eq!(first, component_scope_id("src/pages/admin/Header.tyr"));
        assert_ne!(first, second);
        assert!(first.starts_with("tyr-src%2Fpages%2Fadmin%2FHeader.tyr"));
    }

    #[test]
    fn discovery_keeps_same_named_components_and_reports_invalid_css() {
        static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);
        let project_dir = std::env::temp_dir().join(format!(
            "tyrus-css-discovery-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        let first_dir = project_dir.join("src/pages/admin");
        let second_dir = project_dir.join("src/components");
        std::fs::create_dir_all(&first_dir).unwrap();
        std::fs::create_dir_all(&second_dir).unwrap();
        std::fs::write(
            first_dir.join("Header.tyr"),
            "export const Header = () => <div />;",
        )
        .unwrap();
        std::fs::write(
            second_dir.join("Header.tyr"),
            "export const Header = () => <div />;",
        )
        .unwrap();
        std::fs::write(first_dir.join("Header.css"), ".title { color: red; }").unwrap();
        std::fs::write(second_dir.join("Header.css"), ".title { color: blue; }").unwrap();

        let styles = discover_component_styles(&project_dir).unwrap();
        assert_eq!(styles.len(), 2);
        let first = styles.get("src/pages/admin/Header.tyr").unwrap();
        let second = styles.get("src/components/Header.tyr").unwrap();
        assert_ne!(first.scope_id, second.scope_id);
        assert!(first.css.contains("color: red"));
        assert!(second.css.contains("color: blue"));

        std::fs::write(
            first_dir.join("Header.css"),
            "@unknown-feature { .title { color: red; } }",
        )
        .unwrap();
        let error = discover_component_styles(&project_dir).unwrap_err();
        assert!(error.contains("src/pages/admin/Header.css"));
        assert!(error.contains("unsupported at-rule"));
        std::fs::remove_dir_all(project_dir).unwrap();
    }

    #[test]
    fn selector_lists_preserve_nested_commas_and_quoted_commas() {
        let scoped = scope_component_css(
            ".card:is(.primary, .secondary), [data-label=\"a,b\"]:not(.hidden, .muted) { color: red; }",
            "tyr-src%2Fcomponents%2FCard.tyr",
        )
        .unwrap();
        assert!(scoped.contains(
            "[data-tyr=\"tyr-src%2Fcomponents%2FCard.tyr\"] .card:is(.primary, .secondary)"
        ));
        assert!(scoped.contains(
            "[data-tyr=\"tyr-src%2Fcomponents%2FCard.tyr\"] [data-label=\"a,b\"]:not(.hidden, .muted)"
        ));
        assert!(scoped.contains(
            ".card:is(.primary, .secondary), [data-tyr=\"tyr-src%2Fcomponents%2FCard.tyr\"].card:is(.primary, .secondary)"
        ));
        assert!(scoped.contains(
            "[data-tyr=\"tyr-src%2Fcomponents%2FCard.tyr\"] [data-label=\"a,b\"]:not(.hidden, .muted), [data-tyr=\"tyr-src%2Fcomponents%2FCard.tyr\"][data-label=\"a,b\"]:not(.hidden, .muted)"
        ));
    }

    #[test]
    fn comments_and_braces_inside_strings_do_not_change_rule_boundaries() {
        let scoped = scope_component_css(
            "/* comma, remains a comment */ .card:is(.a, .b), [data-label='c,d'] { --label: 'brace,{value}'; color: red; }",
            "tyr-src%2Fcomponents%2FCard.tyr",
        )
        .unwrap();
        assert!(scoped.contains("/* comma, remains a comment */"));
        assert!(scoped.contains(".card:is(.a, .b)"));
        assert!(scoped.contains("[data-label='c,d']"));
        assert!(scoped.contains("--label: 'brace,{value}'"));
    }

    #[test]
    fn nested_group_rules_are_scoped_and_keyframes_are_preserved() {
        let scoped = scope_component_css(
            "@media (min-width: 40rem) { .card, :focus { color: red; } } @keyframes fade { from { opacity: 0; } to { opacity: 1; } } @font-face { font-family: demo; src: url(\"a,b.woff2\"); }",
            "tyr-src%2FCard.tyr",
        )
        .unwrap();
        assert!(scoped.contains("@media (min-width: 40rem)"));
        assert!(scoped.contains("[data-tyr=\"tyr-src%2FCard.tyr\"] .card"));
        assert!(scoped.contains("[data-tyr=\"tyr-src%2FCard.tyr\"]:focus"));
        assert!(scoped.contains("@keyframes fade { from { opacity: 0; } to { opacity: 1; } }"));
        assert!(scoped.contains("@font-face { font-family: demo; src: url(\"a,b.woff2\"); }"));
    }

    #[test]
    fn unknown_at_rules_fail_instead_of_emitting_potentially_corrupt_css() {
        let error = scope_component_css("@unknown-feature x { .card { color: red; } }", "tyr-x")
            .unwrap_err();
        assert!(error.contains("unsupported at-rule `unknown-feature`"));
    }

    #[test]
    fn global_selectors_and_statement_at_rules_are_rejected_for_scoped_files() {
        assert!(
            scope_component_css("body { margin: 0; }", "tyr-x")
                .unwrap_err()
                .contains("global selector `body`")
        );
        assert!(
            scope_component_css("@import url(\"global.css\");", "tyr-x")
                .unwrap_err()
                .contains("global stylesheet")
        );
    }

    #[test]
    fn malformed_selector_and_unterminated_blocks_fail_with_diagnostics() {
        assert!(scope_component_css(".card:is(.a, .b { color: red; }", "tyr-x").is_err());
        assert!(scope_component_css(".card { color: red;", "tyr-x").is_err());
        assert!(scope_component_css(".card, { color: red; }", "tyr-x").is_err());
        assert!(scope_component_css(".card) { color: red; }", "tyr-x").is_err());
        assert!(scope_component_css(".card { color: fn(]; }", "tyr-x").is_err());
    }
}
