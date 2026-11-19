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
    let keyframes = collect_keyframes(css, scope_id)?;
    let mut parser = CssScopeParser::new(css, scope_id, &keyframes);
    parser.parse_rule_list()
}

fn collect_keyframes(css: &str, scope_id: &str) -> Result<HashMap<String, String>, String> {
    let empty_keyframes = HashMap::new();
    let mut parser = CssScopeParser::new(css, scope_id, &empty_keyframes);
    let mut names = HashMap::new();
    parser.collect_keyframes(&mut names)?;
    Ok(names)
}

struct CssScopeParser<'a> {
    source: &'a str,
    scope_id: &'a str,
    keyframes: &'a HashMap<String, String>,
    cursor: usize,
}

impl<'a> CssScopeParser<'a> {
    fn new(source: &'a str, scope_id: &'a str, keyframes: &'a HashMap<String, String>) -> Self {
        Self {
            source,
            scope_id,
            keyframes,
            cursor: 0,
        }
    }

    fn collect_keyframes(&mut self, names: &mut HashMap<String, String>) -> Result<(), String> {
        let mut ignored = String::new();
        while self.cursor < self.source.len() {
            self.copy_trivia(&mut ignored)?;
            if self.cursor == self.source.len() {
                break;
            }
            let (boundary, delimiter) = self.find_boundary(self.cursor)?;
            let prelude = &self.source[self.cursor..boundary];
            match delimiter {
                b';' => self.cursor = boundary + 1,
                b'{' => {
                    let (body_end, after_block) = self.find_block_end(boundary)?;
                    let body = &self.source[boundary + 1..body_end];
                    if is_keyframes_at_rule(prelude) {
                        let name = keyframe_name(prelude)?;
                        names.insert(name.to_string(), scoped_keyframe_name(self.scope_id, name));
                    } else if is_group_at_rule(prelude) {
                        let empty_keyframes = HashMap::new();
                        let mut nested = CssScopeParser::new(body, self.scope_id, &empty_keyframes);
                        nested.collect_keyframes(names)?;
                    }
                    self.cursor = after_block;
                }
                b'}' => return Err("unexpected closing brace".into()),
                _ => unreachable!(),
            }
        }
        Ok(())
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
                        let mut nested = CssScopeParser::new(body, self.scope_id, self.keyframes);
                        let scoped_body = nested.parse_rule_list()?;
                        output.push_str(prelude);
                        output.push('{');
                        output.push_str(&scoped_body);
                        output.push('}');
                    } else if is_keyframes_at_rule(prelude) || is_declaration_at_rule(prelude) {
                        if is_keyframes_at_rule(prelude) {
                            output.push_str(&rewrite_keyframes_prelude(prelude, self.keyframes)?);
                        } else {
                            output.push_str(prelude);
                        }
                        output.push('{');
                        output.push_str(body);
                        output.push('}');
                    } else if prelude.trim_start().starts_with('@') {
                        return Err(format!(
                            "unsupported at-rule `{}`; use a supported CSS rule or keep it in a global stylesheet",
                            at_rule_name(prelude).unwrap_or("unknown")
                        ));
                    } else {
                        let selectors = scoped_selector_list(prelude, self.scope_id)?;
                        output.push_str(&parse_style_block(body, &selectors, self.keyframes, 0)?);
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

fn scoped_selector_list(prelude: &str, scope_id: &str) -> Result<Vec<String>, String> {
    let selectors = split_selector_list(prelude)?;
    let mut scoped = Vec::with_capacity(selectors.len() * 2);
    let prefix = format!("[data-tyr=\"{scope_id}\"]");
    for selector in selectors {
        let selector = selector.trim();
        if selector.is_empty() {
            return Err("selector lists cannot contain an empty selector".into());
        }
        if is_global_selector(selector) {
            return Err(format!(
                "global selector `{}` is not supported in a component stylesheet; move it to the global `style.css`",
                excerpt(selector)
            ));
        }
        if selector.starts_with(':') {
            scoped.push(format!("{prefix}{selector}"));
        } else {
            scoped.push(format!("{prefix} {selector}"));
            scoped.push(format!("{prefix}{selector}"));
        }
    }
    Ok(scoped)
}

fn parse_style_block(
    source: &str,
    parent_selectors: &[String],
    keyframes: &HashMap<String, String>,
    depth: usize,
) -> Result<String, String> {
    if depth > 64 {
        return Err("nested CSS rules exceed the maximum nesting depth of 64".into());
    }
    let parser = CssScopeParser::new(source, "", keyframes);
    let mut output = String::new();
    let mut declarations_start = 0;
    let mut item_start = 0;
    let mut cursor = 0;
    while cursor < source.len() {
        let (boundary, delimiter) = find_style_boundary(source, cursor)?;
        match delimiter {
            b';' => {
                cursor = boundary + 1;
                item_start = cursor;
            }
            b'{' => {
                let prelude = &source[item_start..boundary];
                if is_custom_property_declaration(prelude) {
                    let (_, after_block) = parser.find_block_end(boundary)?;
                    cursor = after_block;
                    continue;
                }
                let selector = prelude.trim();
                if selector.is_empty() {
                    return Err(
                        "empty nested CSS rules are unsupported in scoped stylesheets".into(),
                    );
                }
                emit_scoped_declarations(
                    &mut output,
                    parent_selectors,
                    &source[declarations_start..item_start],
                    keyframes,
                )?;
                let (body_end, after_block) = parser.find_block_end(boundary)?;
                if selector.starts_with('@') {
                    if !is_group_at_rule(selector) {
                        return Err(format!(
                            "nested at-rule `{}` is unsupported in scoped stylesheets",
                            at_rule_name(selector).unwrap_or("unknown")
                        ));
                    }
                    output.push_str(selector);
                    output.push('{');
                    output.push_str(&parse_style_block(
                        &source[boundary + 1..body_end],
                        parent_selectors,
                        keyframes,
                        depth + 1,
                    )?);
                    output.push('}');
                } else {
                    let nested_selectors = expand_nested_selector_list(parent_selectors, selector)?;
                    output.push_str(&parse_style_block(
                        &source[boundary + 1..body_end],
                        &nested_selectors,
                        keyframes,
                        depth + 1,
                    )?);
                }
                cursor = after_block;
                declarations_start = after_block;
                item_start = after_block;
            }
            b'}' => return Err("unexpected closing brace in CSS declarations".into()),
            _ => {
                emit_scoped_declarations(
                    &mut output,
                    parent_selectors,
                    &source[declarations_start..],
                    keyframes,
                )?;
                declarations_start = source.len();
                cursor = source.len();
            }
        }
    }
    if declarations_start < source.len() {
        emit_scoped_declarations(
            &mut output,
            parent_selectors,
            &source[declarations_start..],
            keyframes,
        )?;
    }
    Ok(output)
}

fn emit_scoped_declarations(
    output: &mut String,
    selectors: &[String],
    declarations: &str,
    keyframes: &HashMap<String, String>,
) -> Result<(), String> {
    if declarations.trim().is_empty() {
        return Ok(());
    }
    validate_declaration_block(declarations)?;
    output.push_str(&selectors.join(", "));
    output.push('{');
    output.push_str(&rewrite_animation_declarations(declarations, keyframes)?);
    output.push('}');
    Ok(())
}

fn find_style_boundary(source: &str, start: usize) -> Result<(usize, u8), String> {
    let bytes = source.as_bytes();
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
            cursor = skip_comment(source, cursor)?;
            continue;
        }
        match byte {
            b'\'' | b'"' => quote = Some(byte),
            b'(' => parentheses += 1,
            b')' if parentheses == 0 => return Err("unmatched `)` in CSS declarations".into()),
            b')' => parentheses -= 1,
            b'[' => brackets += 1,
            b']' if brackets == 0 => return Err("unmatched `]` in CSS declarations".into()),
            b']' => brackets -= 1,
            b';' if parentheses == 0 && brackets == 0 => return Ok((cursor, byte)),
            b'{' if parentheses == 0 && brackets == 0 => return Ok((cursor, byte)),
            b'}' if parentheses == 0 && brackets == 0 => return Ok((cursor, byte)),
            b'\\' => cursor = (cursor + 2).min(bytes.len()),
            _ => {}
        }
        cursor += 1;
    }
    if quote.is_some() || parentheses != 0 || brackets != 0 {
        return Err("unbalanced string, function, or attribute in CSS declarations".into());
    }
    Ok((bytes.len(), 0))
}

fn expand_nested_selector_list(parents: &[String], nested: &str) -> Result<Vec<String>, String> {
    const MAX_EXPANDED_SELECTORS: usize = 4096;
    let nested_selectors = split_selector_list(nested)?;
    let expansion_count = parents.len().saturating_mul(nested_selectors.len());
    if expansion_count > MAX_EXPANDED_SELECTORS {
        return Err(format!(
            "nested CSS selector expansion exceeds the limit of {MAX_EXPANDED_SELECTORS} selectors"
        ));
    }
    let mut expanded = Vec::with_capacity(expansion_count);
    for parent in parents {
        for selector in &nested_selectors {
            let selector = selector.trim();
            if selector.is_empty() {
                return Err("nested selector lists cannot contain an empty selector".into());
            }
            let (selector, replaced_parent) = replace_nesting_parent(selector, parent)?;
            if replaced_parent {
                expanded.push(selector);
            } else {
                expanded.push(format!("{parent} {selector}"));
            }
        }
    }
    Ok(expanded)
}

fn replace_nesting_parent(selector: &str, parent: &str) -> Result<(String, bool), String> {
    let bytes = selector.as_bytes();
    let mut output = String::with_capacity(selector.len() + parent.len());
    let mut cursor = 0;
    let mut quote = None;
    let mut brackets = 0_u32;
    let mut replaced_parent = false;
    while cursor < bytes.len() {
        let byte = bytes[cursor];
        if let Some(delimiter) = quote {
            if byte == b'\\' {
                let end = (cursor + 2).min(bytes.len());
                output.push_str(&selector[cursor..end]);
                cursor = end;
                continue;
            }
            if byte == delimiter {
                quote = None;
            }
            output.push(char::from(byte));
            cursor += 1;
            continue;
        }
        if bytes[cursor..].starts_with(b"/*") {
            let end = skip_comment(selector, cursor)?;
            output.push_str(&selector[cursor..end]);
            cursor = end;
            continue;
        }
        if byte == b'\\' {
            let end = (cursor + 2).min(bytes.len());
            output.push_str(&selector[cursor..end]);
            cursor = end;
            continue;
        }
        match byte {
            b'\'' | b'"' => {
                quote = Some(byte);
                output.push(char::from(byte));
            }
            b'[' => {
                brackets += 1;
                output.push('[');
            }
            b']' => {
                brackets = brackets.saturating_sub(1);
                output.push(']');
            }
            b'&' if brackets == 0 => {
                output.push_str(parent);
                replaced_parent = true;
            }
            _ => output.push(char::from(byte)),
        }
        cursor += 1;
    }
    if quote.is_some() || brackets != 0 {
        return Err("unbalanced string or attribute in nested CSS selector".into());
    }
    Ok((output, replaced_parent))
}

fn keyframe_name(prelude: &str) -> Result<&str, String> {
    let name_start = prelude.find(char::is_whitespace).unwrap_or(prelude.len());
    let rest = prelude[name_start..].trim();
    let name_end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let name = &rest[..name_end];
    if name.is_empty()
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        return Err("scoped keyframes require a plain identifier name".into());
    }
    Ok(name)
}

fn scoped_keyframe_name(scope_id: &str, name: &str) -> String {
    let mut scoped = String::with_capacity(7 + scope_id.len() * 2 + name.len());
    scoped.push_str("tyr-kf-");
    for byte in scope_id.bytes() {
        scoped.push(hex_digit(byte >> 4));
        scoped.push(hex_digit(byte & 0x0f));
    }
    scoped.push('-');
    scoped.push_str(name);
    scoped
}

fn rewrite_keyframes_prelude(
    prelude: &str,
    keyframes: &HashMap<String, String>,
) -> Result<String, String> {
    let name = keyframe_name(prelude)?;
    let scoped = keyframes
        .get(name)
        .ok_or_else(|| format!("missing scoped keyframe mapping for `{name}`"))?;
    let name_start = prelude.find(char::is_whitespace).unwrap_or(prelude.len());
    let rest = &prelude[name_start..];
    let leading = rest.len() - rest.trim_start().len();
    let token_end = name_start + leading + name.len();
    let mut output = String::with_capacity(prelude.len() + scoped.len());
    output.push_str(&prelude[..name_start + leading]);
    output.push_str(scoped);
    output.push_str(&prelude[token_end..]);
    Ok(output)
}

fn rewrite_animation_declarations(
    declarations: &str,
    keyframes: &HashMap<String, String>,
) -> Result<String, String> {
    let bytes = declarations.as_bytes();
    let mut output = String::with_capacity(declarations.len());
    let mut start = 0;
    let mut cursor = 0;
    let mut quote = None;
    let mut parentheses = 0_u32;
    let mut braces = 0_u32;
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
            cursor = skip_comment(declarations, cursor)?;
            continue;
        }
        match byte {
            b'\'' | b'"' => quote = Some(byte),
            b'(' => parentheses += 1,
            b')' => parentheses = parentheses.saturating_sub(1),
            b'{' => braces += 1,
            b'}' => braces = braces.saturating_sub(1),
            b';' if parentheses == 0 && braces == 0 => {
                output.push_str(&rewrite_animation_declaration(
                    &declarations[start..cursor],
                    keyframes,
                )?);
                output.push(';');
                start = cursor + 1;
            }
            b'\\' => cursor = (cursor + 2).min(bytes.len()),
            _ => {}
        }
        cursor += 1;
    }
    output.push_str(&rewrite_animation_declaration(
        &declarations[start..],
        keyframes,
    )?);
    Ok(output)
}

fn rewrite_animation_declaration(
    declaration: &str,
    keyframes: &HashMap<String, String>,
) -> Result<String, String> {
    let Some(colon) = find_declaration_property_colon(declaration)? else {
        return Ok(declaration.to_string());
    };
    let property = remove_css_comments(&declaration[..colon])?
        .trim()
        .to_ascii_lowercase();
    if !is_animation_property(&property) {
        return Ok(declaration.to_string());
    }
    let value_start = colon + 1;
    let rewritten = rewrite_animation_value(&declaration[value_start..], keyframes)?;
    Ok(format!("{}{rewritten}", &declaration[..value_start]))
}

fn find_declaration_property_colon(declaration: &str) -> Result<Option<usize>, String> {
    let bytes = declaration.as_bytes();
    let mut cursor = 0;
    while cursor < bytes.len() {
        if bytes[cursor..].starts_with(b"/*") {
            cursor = skip_comment(declaration, cursor)?;
        } else if bytes[cursor] == b'\\' {
            cursor = (cursor + 2).min(bytes.len());
        } else if bytes[cursor] == b':' {
            return Ok(Some(cursor));
        } else {
            cursor += 1;
        }
    }
    Ok(None)
}

fn remove_css_comments(source: &str) -> Result<String, String> {
    let bytes = source.as_bytes();
    let mut output = String::with_capacity(source.len());
    let mut cursor = 0;
    let mut segment_start = 0;
    while cursor < bytes.len() {
        if bytes[cursor..].starts_with(b"/*") {
            output.push_str(&source[segment_start..cursor]);
            cursor = skip_comment(source, cursor)?;
            segment_start = cursor;
        } else {
            cursor += 1;
        }
    }
    output.push_str(&source[segment_start..]);
    Ok(output)
}

fn is_animation_property(property: &str) -> bool {
    ["", "-webkit-", "-moz-", "-o-"].iter().any(|prefix| {
        property
            .strip_prefix(prefix)
            .is_some_and(|name| matches!(name, "animation" | "animation-name"))
    })
}

fn rewrite_animation_value(
    value: &str,
    keyframes: &HashMap<String, String>,
) -> Result<String, String> {
    let bytes = value.as_bytes();
    let mut output = String::with_capacity(value.len());
    let mut cursor = 0;
    let mut token_start = 0;
    let mut quote = None;
    let mut parentheses = 0_u32;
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
            cursor = skip_comment(value, cursor)?;
            continue;
        }
        if parentheses == 0 && (byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')) {
            let start = cursor;
            cursor += 1;
            while cursor < bytes.len()
                && (bytes[cursor].is_ascii_alphanumeric() || matches!(bytes[cursor], b'_' | b'-'))
            {
                cursor += 1;
            }
            output.push_str(&value[token_start..start]);
            let token = &value[start..cursor];
            let is_function = next_non_trivia(value, cursor)?.is_some_and(|next| next == b'(');
            output.push_str(if is_function {
                token
            } else {
                keyframes.get(token).map_or(token, String::as_str)
            });
            token_start = cursor;
            continue;
        }
        match byte {
            b'\'' | b'"' => quote = Some(byte),
            b'(' => parentheses += 1,
            b')' => parentheses = parentheses.saturating_sub(1),
            _ => {}
        }
        cursor += 1;
    }
    output.push_str(&value[token_start..]);
    Ok(output)
}

fn next_non_trivia(source: &str, mut cursor: usize) -> Result<Option<u8>, String> {
    let bytes = source.as_bytes();
    while cursor < bytes.len() {
        if bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        } else if bytes[cursor..].starts_with(b"/*") {
            cursor = skip_comment(source, cursor)?;
        } else {
            return Ok(Some(bytes[cursor]));
        }
    }
    Ok(None)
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
    let mut declaration_start = 0;
    let mut quote = None;
    let mut parentheses = 0_u32;
    let mut brackets = 0_u32;
    let mut custom_property_braces = 0_u32;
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
            b'{' if parentheses == 0 && brackets == 0 => {
                if custom_property_braces > 0 {
                    custom_property_braces += 1;
                } else if is_custom_property_declaration(&block[declaration_start..cursor]) {
                    custom_property_braces = 1;
                } else {
                    return Err("nested CSS rules are unsupported in scoped stylesheets".into());
                }
            }
            b'}' if parentheses == 0 && brackets == 0 && custom_property_braces > 0 => {
                custom_property_braces -= 1;
            }
            b'}' if parentheses == 0 && brackets == 0 => {
                return Err("unexpected closing brace in CSS declarations".into());
            }
            b';' if parentheses == 0 && brackets == 0 && custom_property_braces == 0 => {
                declaration_start = cursor + 1;
            }
            b'\\' => cursor = (cursor + 2).min(bytes.len()),
            _ => {}
        }
        cursor += 1;
    }
    if quote.is_some() || parentheses != 0 || brackets != 0 || custom_property_braces != 0 {
        return Err(
            "unbalanced string, function, attribute, or custom property block in CSS declarations"
                .into(),
        );
    }
    Ok(())
}

fn is_custom_property_declaration(declaration: &str) -> bool {
    let Some(colon) = declaration.find(':') else {
        return false;
    };
    let property = declaration[..colon].trim();
    property.starts_with("--")
        && property.len() > 2
        && !property.bytes().any(|byte| byte.is_ascii_whitespace())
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
        Some(
            "media" | "supports" | "container" | "layer" | "document" | "scope" | "starting-style"
        )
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
        )
    )
}

fn excerpt(source: &str) -> String {
    source.trim().chars().take(48).collect()
}

#[cfg(test)]
mod tests {
    use super::{
        component_scope_id, discover_component_styles, scope_component_css, scoped_keyframe_name,
    };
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
    fn brace_valued_custom_properties_are_preserved_and_do_not_split_animation_declarations() {
        let scoped = scope_component_css(
            ".card { --theme: { color: red; nested: { gap: 1px; }; }; animation: pulse 1s; } @keyframes pulse { to { opacity: 0; } }",
            "tyr-src%2Fcomponents%2FCard.tyr",
        )
        .unwrap();
        let scoped_name = scoped_keyframe_name("tyr-src%2Fcomponents%2FCard.tyr", "pulse");
        assert!(scoped.contains("--theme: { color: red; nested: { gap: 1px; }; };"));
        assert!(scoped.contains(&format!("animation: {scoped_name} 1s;")));
    }

    #[test]
    fn nested_style_rules_expand_parent_selectors_and_validate_custom_property_blocks() {
        let nested = scope_component_css(
            ".card, .panel { color: red; &:hover, > .item { color: blue; .label { opacity: 1; @media (hover: hover) { color: green; } } } .icon[data-content=\"&\"] { color: green; } }",
            "tyr-x",
        )
        .unwrap();
        assert!(nested.contains("[data-tyr=\"tyr-x\"] .card, [data-tyr=\"tyr-x\"].card, [data-tyr=\"tyr-x\"] .panel, [data-tyr=\"tyr-x\"].panel{ color: red;}"), "{nested}");
        assert!(nested.contains("[data-tyr=\"tyr-x\"] .card:hover"));
        assert!(nested.contains("[data-tyr=\"tyr-x\"].card:hover"));
        assert!(nested.contains("[data-tyr=\"tyr-x\"] .card > .item"));
        assert!(nested.contains("[data-tyr=\"tyr-x\"] .card:hover .label"));
        assert!(
            nested.contains("@media (hover: hover){[data-tyr=\"tyr-x\"] .card:hover .label,"),
            "{nested}"
        );
        assert!(nested.contains("{ color: green; }}"));
        assert!(nested.contains("[data-tyr=\"tyr-x\"] .card .icon[data-content=\"&\"]"));
        assert!(scope_component_css(".card { --theme: { color: red; }", "tyr-x").is_err());
    }

    #[test]
    fn nested_css_rejects_excessive_selector_expansion_and_depth() {
        let selectors = (0..2049)
            .map(|index| format!(".selector-{index}"))
            .collect::<Vec<_>>()
            .join(", ");
        let selector_error = scope_component_css(
            &format!("{selectors} {{ & .child {{ color: red; }} }}"),
            "tyr-x",
        )
        .unwrap_err();
        assert!(selector_error.contains("selector expansion exceeds the limit"));

        let mut deeply_nested = String::new();
        for index in 0..=65 {
            deeply_nested.push_str(&format!(".nested-{index} {{ "));
        }
        deeply_nested.push_str("color: red;");
        for _ in 0..=65 {
            deeply_nested.push_str(" }");
        }
        let depth_error = scope_component_css(&deeply_nested, "tyr-x").unwrap_err();
        assert!(depth_error.contains("maximum nesting depth of 64"));
    }

    #[test]
    fn nested_group_rules_are_scoped_and_keyframes_are_preserved() {
        let scoped = scope_component_css(
            "@media (min-width: 40rem) { .card, :focus { animation: fade 1s ease; color: red; } } @keyframes fade { from { opacity: 0; } to { opacity: 1; } } @font-face { font-family: demo; src: url(\"a,b.woff2\"); }",
            "tyr-src%2FCard.tyr",
        )
        .unwrap();
        assert!(scoped.contains("@media (min-width: 40rem)"));
        assert!(scoped.contains("[data-tyr=\"tyr-src%2FCard.tyr\"] .card"));
        assert!(scoped.contains("[data-tyr=\"tyr-src%2FCard.tyr\"]:focus"));
        let scoped_name = scoped_keyframe_name("tyr-src%2FCard.tyr", "fade");
        assert!(scoped.contains(&format!(
            "@keyframes {scoped_name} {{ from {{ opacity: 0; }} to {{ opacity: 1; }} }}"
        )));
        assert!(scoped.contains(&format!("animation: {scoped_name} 1s ease")));
        assert!(scoped.contains("@font-face { font-family: demo; src: url(\"a,b.woff2\"); }"));
    }

    #[test]
    fn starting_style_rules_keep_component_scope_at_root_and_when_nested() {
        let scoped = scope_component_css(
            "@starting-style { .dialog { opacity: 0; } } .card { @starting-style { opacity: 0; } }",
            "tyr-src%2Fcomponents%2FDialog.tyr",
        )
        .unwrap();
        let scope = "[data-tyr=\"tyr-src%2Fcomponents%2FDialog.tyr\"]";
        assert!(
            scoped.contains(&format!(
                "@starting-style {{ {scope} .dialog, {scope}.dialog"
            )),
            "{scoped}"
        );
        assert!(
            scoped.contains(&format!("@starting-style{{{scope} .card, {scope}.card")),
            "{scoped}"
        );
    }

    #[test]
    fn keyframe_names_are_unique_per_component_and_animation_names_follow_them() {
        let first = scope_component_css(
            "@keyframes pulse { to { opacity: 0; } } @keyframes steps { to { opacity: 1; } } .first { animation-name: pulse; animation-name: globalPulse; animation: pulse 1s steps(2, end), 2s pulse; animation: steps(2, end) 1s steps; -webkit-animation-name: pulse; -webkit-animation: pulse 1s; --label: pulse; content: 'pulse'; }",
            "tyr-src%2Fpages%2FFirst.tyr",
        )
        .unwrap();
        let second = scope_component_css(
            "@keyframes pulse { to { opacity: 1; } } .second { animation: pulse 2s; }",
            "tyr-src%2Fpages%2FSecond.tyr",
        )
        .unwrap();
        let first_name = scoped_keyframe_name("tyr-src%2Fpages%2FFirst.tyr", "pulse");
        let second_name = scoped_keyframe_name("tyr-src%2Fpages%2FSecond.tyr", "pulse");
        assert_ne!(first_name, second_name);
        assert!(first.contains(&format!("@keyframes {first_name}")));
        assert!(first.contains(&format!("animation-name: {first_name}")));
        assert!(first.contains("animation-name: globalPulse"));
        assert!(first.contains(&format!(
            "animation: {first_name} 1s steps(2, end), 2s {first_name}"
        )));
        assert!(first.contains(&format!("-webkit-animation-name: {first_name}")));
        assert!(first.contains(&format!("-webkit-animation: {first_name} 1s")));
        let steps_name = scoped_keyframe_name("tyr-src%2Fpages%2FFirst.tyr", "steps");
        assert!(first.contains(&format!("animation: steps(2, end) 1s {steps_name}")));
        assert!(first.contains("--label: pulse"));
        assert!(first.contains("content: 'pulse'"));
        assert!(second.contains(&format!("@keyframes {second_name}")));
        assert!(second.contains(&format!("animation: {second_name} 2s")));
    }

    #[test]
    fn animation_rewriting_ignores_comments_around_the_property_name_and_colon() {
        let scoped = scope_component_css(
            "@keyframes pulse { to { opacity: 0; } } .card { /* colon: in comment */ animation /* property: note */ : pulse 1s; /* leading property comment */ animation-name: pulse; }",
            "tyr-src%2Fcomponents%2FCard.tyr",
        )
        .unwrap();
        let name = scoped_keyframe_name("tyr-src%2Fcomponents%2FCard.tyr", "pulse");
        assert!(scoped.contains(&format!("animation /* property: note */ : {name} 1s")));
        assert!(scoped.contains("/* colon: in comment */"));
        assert!(scoped.contains("/* leading property comment */"));
        assert!(scoped.contains(&format!("animation-name: {name}")));
    }

    #[test]
    fn unsupported_keyframe_name_forms_fail_with_a_clear_error() {
        let error = scope_component_css(
            "@keyframes 'fade in' { to { opacity: 0; } }",
            "tyr-src%2FCard.tyr",
        )
        .unwrap_err();
        assert!(error.contains("scoped keyframes require a plain identifier name"));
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
