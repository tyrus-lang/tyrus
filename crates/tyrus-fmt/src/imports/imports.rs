use std::collections::BTreeSet;

use tyrus_core::ast::{ExportDecl, Program};
use tyrus_core::lexer::{Token, lex_spanned};

/// Removes the imported names that nothing in `source` mentions.
///
/// The formatter sees one file and no types, so it removes only what it can
/// prove unused. The name of a type may be required without being written, since
/// the members of a value are visible only where its type is imported
/// (`const server = http();` needs `HttpServer`), so a capitalized name stays.
pub(crate) fn remove_unused_imports(program: &mut Program, source: &str) {
    let Some(mut used) = mentioned_names(program, source) else {
        return;
    };
    for export in &program.exports {
        if let ExportDecl::Named { local, .. } = export {
            used.insert(local.clone());
        }
    }
    for import in &mut program.imports {
        import.specifiers.retain(|specifier| {
            may_name_a_type(&specifier.local) || used.contains(&specifier.local)
        });
    }
    program
        .imports
        .retain(|import| !import.specifiers.is_empty());
}

fn may_name_a_type(name: &str) -> bool {
    name.trim_start_matches(['_', '$'])
        .starts_with(char::is_uppercase)
}

/// Every identifier written outside the import declarations. A member after a
/// `.` is not a mention of the imported name, and a template literal is searched
/// for words because its interpolations are lexed on their own.
fn mentioned_names(program: &Program, source: &str) -> Option<BTreeSet<String>> {
    let tokens = lex_spanned(source).ok()?;
    let mut names = BTreeSet::new();
    let mut after_dot = false;
    for (token, range) in &tokens {
        let is_member = std::mem::replace(
            &mut after_dot,
            matches!(token, Token::Dot | Token::OptChain),
        );
        let in_import = program
            .imports
            .iter()
            .any(|import| (import.span.start..import.span.end).contains(&range.start));
        if in_import || is_member {
            continue;
        }
        match token {
            Token::TemplateLit(text) => names.extend(
                text.split(|character: char| {
                    !character.is_alphanumeric() && !matches!(character, '_' | '$')
                })
                .flat_map(|word| [word, word.trim_start_matches('$')])
                .filter(|word| !word.is_empty())
                .map(str::to_string),
            ),
            _ => {
                if let Some(text) = source.get(range.clone()) {
                    names.insert(text.to_string());
                }
            }
        }
    }
    Some(names)
}

pub(crate) fn sort_imports(program: &mut Program) {
    for import in &mut program.imports {
        import.specifiers.sort_by(|a, b| {
            a.imported
                .cmp(&b.imported)
                .then_with(|| a.local.cmp(&b.local))
        });
    }
    program.imports.sort_by(|a, b| {
        let a_is_lang = a.source.starts_with("tyrus:");
        let b_is_lang = b.source.starts_with("tyrus:");
        if a_is_lang != b_is_lang {
            return b_is_lang.cmp(&a_is_lang);
        }
        let a_key = a.source.trim_start_matches(['.', '/']);
        let b_key = b.source.trim_start_matches(['.', '/']);
        a_key.cmp(b_key)
    });
}
