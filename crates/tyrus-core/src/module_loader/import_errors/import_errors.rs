//! What is wrong with an `import` or an `export`, said at the place that says it.

use std::ops::Range;
use std::path::Path;

use super::{ModuleLoader, display_relative, native_builtins};
use crate::analysis::{AnalysisDiagnostic, DiagnosticSeverity, render_diagnostic};
use crate::ast::{DEFAULT_EXPORT, ExportDecl, Program};
use crate::module_types::ModuleExports;
use crate::project::resolve_import_path_in_project;
use crate::span::Span;
use crate::type_checker::closest_name;

/// The longest list of exports an error shows.
const LISTED_EXPORTS: usize = 8;

/// The file an import error is about.
#[derive(Clone, Copy)]
pub(super) struct ImportSite<'a> {
    pub(super) path: &'a Path,
    pub(super) source: &'a str,
}

/// A message with its suggestions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportProblem {
    pub code: &'static str,
    pub message: String,
    pub help: Vec<String>,
}

impl ImportProblem {
    pub(super) fn new(code: &'static str, message: String, help: Vec<String>) -> Self {
        Self {
            code,
            message,
            help,
        }
    }
}

impl ImportProblem {
    /// Whether the module is what is wrong, and not a name taken from it.
    #[must_use]
    pub fn names_the_module(&self) -> bool {
        self.message.starts_with(UNKNOWN_NATIVE_MODULE)
    }
}

const UNKNOWN_NATIVE_MODULE: &str = "unsupported native module";

fn unknown_native_module(module: &str) -> ImportProblem {
    ImportProblem::new(
        "E0432",
        format!("{UNKNOWN_NATIVE_MODULE} `{module}`"),
        closest_name(module, super::NATIVE_MODULES.iter().copied())
            .map(|similar| format!("replace `{module}` with `{similar}`"))
            .into_iter()
            .collect(),
    )
}

/// Why `imported` cannot be taken from the native module `module`.
#[must_use]
pub fn missing_native_export(module: &str, imported: &str) -> ImportProblem {
    match native_builtins(module) {
        Some(symbols) => missing_export(
            &ModuleExports::from_native(symbols.clone()),
            module,
            imported,
        ),
        None => unknown_native_module(module),
    }
}

impl ImportSite<'_> {
    /// `problem` with the words `written` underlined inside the statement at `span`.
    pub(super) fn render(self, span: Span, written: &str, problem: ImportProblem) -> String {
        render_diagnostic(
            self.path,
            self.source,
            &AnalysisDiagnostic {
                code: problem.code.to_string(),
                range: written_inside(self.source, span, written),
                severity: DiagnosticSeverity::Error,
                message: problem.message,
                related: Vec::new(),
                help: problem.help,
            },
        )
    }

    pub(super) fn duplicate_import(self, span: Span, name: &str) -> String {
        self.render(
            span,
            name,
            ImportProblem::new(
                "E0428",
                format!("duplicate imported name `{name}`"),
                vec![format!(
                    "import one of them under another name: `{name} as other`"
                )],
            ),
        )
    }

    pub(super) fn undeclared_export(self, program: &Program, name: &str) -> String {
        let imported = program
            .imports
            .iter()
            .find(|import| import.specifiers.iter().any(|item| item.local == name));
        let help = match imported {
            Some(import) => format!(
                "`{name}` is imported here: forward it with `export {{ {name} }} from \"{}\";`",
                import.source
            ),
            None => format!("declare `{name}` in this file before exporting it"),
        };
        self.render(
            export_of(program, name),
            name,
            ImportProblem::new(
                "E0425",
                format!("cannot export undeclared name `{name}`"),
                vec![help],
            ),
        )
    }

    pub(super) fn duplicate_export(self, program: &Program, name: &str) -> String {
        self.render(
            export_of(program, name),
            name,
            ImportProblem::new(
                "E0428",
                format!("duplicate export `{name}`"),
                vec![format!("export `{name}` once")],
            ),
        )
    }
}

/// The last `export` statement that publishes `name`, or that names it.
fn export_of(program: &Program, name: &str) -> Span {
    program
        .exports
        .iter()
        .rev()
        .find_map(|export| match export {
            ExportDecl::Named {
                exported,
                local,
                span,
                ..
            } if exported == name || local == name => Some(*span),
            ExportDecl::Re {
                exported,
                imported,
                span,
                ..
            } if exported == name || imported == name => Some(*span),
            _ => None,
        })
        .or_else(|| {
            program
                .exports
                .iter()
                .rev()
                .find_map(|export| match export {
                    ExportDecl::All { span, .. } => Some(*span),
                    _ => None,
                })
        })
        .unwrap_or(Span::DUMMY)
}

/// The last place inside `span` that writes `written` as a whole word.
fn written_inside(source: &str, span: Span, written: &str) -> Range<usize> {
    let whole = span.start.min(source.len())..span.end.min(source.len());
    let Some(statement) = source.get(whole.clone()) else {
        return whole;
    };
    let is_word = |letter: char| letter.is_alphanumeric() || letter == '_';
    statement
        .rmatch_indices(written)
        .find(|(start, _)| {
            !statement[..*start].chars().next_back().is_some_and(is_word)
                && !statement[start + written.len()..]
                    .chars()
                    .next()
                    .is_some_and(is_word)
        })
        .map_or(whole, |(start, _)| {
            span.start + start..span.start + start + written.len()
        })
}

/// Why `imported` cannot be taken from `module`, which does not export it.
#[must_use]
pub fn missing_export(exports: &ModuleExports, module: &str, imported: &str) -> ImportProblem {
    if imported == DEFAULT_EXPORT {
        return ImportProblem::new(
            "E0432",
            format!("module `{module}` has no default export"),
            vec![format!(
                "add `export default <name>;` to `{module}`, or import a named export instead"
            )],
        );
    }
    if exports.is_default_only(imported) {
        return ImportProblem::new(
            "E0432",
            format!("module `{module}` exports `{imported}` as default, not as a named export"),
            vec![format!(
                "remove the braces and import the default export: `import {imported} from \"{module}\";`"
            )],
        );
    }
    let mut names = exports
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| *name != DEFAULT_EXPORT && !name.starts_with("__"))
        .collect::<Vec<_>>();
    names.sort_unstable();
    let help = if let Some(similar) = closest_name(imported, names.iter().copied()) {
        vec![format!("replace `{imported}` with `{similar}`")]
    } else if names.is_empty() {
        vec![format!("`{module}` exports nothing by name")]
    } else if names.len() <= LISTED_EXPORTS {
        vec![format!("`{module}` exports `{}`", names.join("`, `"))]
    } else {
        Vec::new()
    };
    ImportProblem::new(
        "E0432",
        format!("module `{module}` does not export `{imported}`"),
        help,
    )
}

impl ModuleLoader<'_> {
    /// Refuses a file whose `import` or `export ... from` names a module that
    /// cannot be loaded from it, before any of them is loaded.
    pub(super) fn check_module_sources(
        &self,
        site: ImportSite<'_>,
        program: &Program,
    ) -> Result<(), String> {
        let imports = program
            .imports
            .iter()
            .map(|import| (import.source.as_str(), import.span));
        let exports = program.exports.iter().filter_map(|export| match export {
            ExportDecl::Re { source, span, .. } | ExportDecl::All { source, span } => {
                Some((source.as_str(), *span))
            }
            ExportDecl::Named { .. } => None,
        });
        for (module, span) in imports.chain(exports) {
            if let Some(problem) = self.module_problem(site.path, module) {
                return Err(site.render(span, &format!("\"{module}\""), problem));
            }
        }
        Ok(())
    }

    fn module_problem(&self, importer: &Path, module: &str) -> Option<ImportProblem> {
        if module.starts_with("tyrus:") {
            return self
                .sandbox
                .refusal(module)
                .or_else(|| test_framework_outside_test_file(importer, module))
                .or_else(|| {
                    native_builtins(module)
                        .is_none()
                        .then(|| unknown_native_module(module))
                });
        }
        let dependency = match resolve_import_path_in_project(
            &self.root,
            &self.imports,
            importer,
            module,
        ) {
            Ok(dependency) => dependency,
            Err(message) => {
                let is_missing_file = message.starts_with("could not find module");
                return Some(ImportProblem::new(
                        if is_missing_file { "E0583" } else { "E0432" },
                        message,
                        vec![if is_missing_file {
                            "create the file, or fix the path: it is relative to the file that imports it"
                        } else {
                            "use a relative path such as `./module`, an import alias declared in tyrus.json, or a `tyrus:` module"
                        }
                        .to_string()],
                    ));
            }
        };
        if dependency
            .extension()
            .is_none_or(|extension| extension != "tyr")
        {
            return Some(ImportProblem::new(
                "E0432",
                format!("`{module}` is not a Tyrus source file"),
                vec!["import a file with the `.tyr` extension".to_string()],
            ));
        }
        if !self.root.as_os_str().is_empty() && !dependency.starts_with(&self.root) {
            return Some(ImportProblem::new(
                "E0432",
                format!("import `{module}` resolves outside the project root"),
                vec![format!("move the file into `{}`", self.root.display())],
            ));
        }
        let start = self
            .visiting
            .iter()
            .position(|candidate| *candidate == dependency)?;
        let cycle = self.visiting[start..]
            .iter()
            .chain(std::iter::once(&dependency))
            .map(|file| super::module_graph_path(&self.root, file))
            .collect::<Vec<_>>()
            .join(" -> ");
        Some(ImportProblem::new(
            "E3323",
            format!("circular module import: {cycle}"),
            vec![
                "move what the files share into a module that imports neither of them".to_string(),
            ],
        ))
    }
}

/// Why `module` cannot be imported by a file that is not a test.
fn test_framework_outside_test_file(importer: &Path, module: &str) -> Option<ImportProblem> {
    if module != crate::test::MODULE || crate::test::is_test_file(importer) {
        return None;
    }
    let part = |part: Option<&std::ffi::OsStr>, otherwise: &str| {
        part.and_then(|part| part.to_str())
            .unwrap_or(otherwise)
            .to_string()
    };
    let name = part(importer.file_name(), "this file");
    let stem = part(importer.file_stem(), "example");
    Some(ImportProblem::new(
        "E0434",
        format!("`{module}` can only be imported by a test file, and `{name}` is not one"),
        vec![format!(
            "rename it to `{stem}.test.tyr`, or move the import into a `*.test.tyr` file such as `__tests__/{stem}.test.tyr`"
        )],
    ))
}

pub(super) fn protected_export(
    imported: &str,
    module: &str,
    importer: &Path,
    scope: &Path,
) -> ImportProblem {
    let folder = display_relative(scope, scope);
    let importing = display_relative(importer, scope);
    ImportProblem::new(
        "E3308",
        format!(
            "`{imported}` is a protected export of `{module}` and cannot be imported from `{importing}`; `export protect` limits it to `{folder}` and its subfolders"
        ),
        vec![format!(
            "drop `protect` from the declaration of `{imported}`, or move `{importing}` into `{folder}`"
        )],
    )
}
