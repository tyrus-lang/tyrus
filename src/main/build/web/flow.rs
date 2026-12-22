//! Names and control flow that JavaScript cannot write where Tyrus does: a
//! `return`, a `break` or a `?` inside an expression, finalizers, and names
//! that are not free in the generated module.

use super::*;

/// What surrounds the statement being written, from the outside in.
pub(super) enum Flow {
    Function {
        /// Whether something inside an expression returns from the function.
        exits: bool,
        failure: UnhandledFailure,
    },
    /// Statements that give an expression its value, written as a function
    /// called on the spot.
    Value {
        awaits: bool,
    },
    Loop {
        /// The loop is an expression, so `break` carries its value.
        value: bool,
        awaits: bool,
        /// Whether something inside an expression leaves or repeats the loop.
        jumps: bool,
    },
    Switch,
    /// A scope with finalizers, by the name of the variable that keeps them.
    Finalizers(String),
}

/// What reaching the end of an `onfail` handler does.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum UnhandledFailure {
    Returns,
    ReturnsError,
    Throws,
}

impl UnhandledFailure {
    pub(super) fn of(is_async: bool, ret_type: &Type, throws: &[Type]) -> Self {
        let returned = match ret_type {
            Type::Apply { name, args } if is_async && name == "Promise" => args.first(),
            ty => Some(ty),
        };
        let is_result = match returned {
            Some(Type::Result { .. }) => true,
            Some(Type::Apply { name, .. }) => name == "Result",
            _ => false,
        };
        if is_result {
            Self::ReturnsError
        } else if throws.is_empty() {
            Self::Returns
        } else {
            Self::Throws
        }
    }
}

/// Words JavaScript keeps for itself, and the name of the function that builds
/// every element.
const RESERVED_NAMES: &[&str] = &[
    "arguments",
    "await",
    "case",
    "catch",
    "class",
    "const",
    "debugger",
    "default",
    "delete",
    "do",
    "enum",
    "eval",
    "export",
    "extends",
    "finally",
    "function",
    "h",
    "implements",
    "import",
    "instanceof",
    "interface",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "static",
    "super",
    "this",
    "typeof",
    "undefined",
    "var",
    "void",
    "with",
    "yield",
];

/// What the runtime takes from the browser. A declaration of the program with
/// one of these names would hide it from the runtime, which shares the module.
const BROWSER_GLOBALS: &[&str] = &[
    "AbortController",
    "Array",
    "ArrayBuffer",
    "Audio",
    "AudioContext",
    "BigInt",
    "Blob",
    "Boolean",
    "BroadcastChannel",
    "CSS",
    "CustomEvent",
    "DOMException",
    "DataTransfer",
    "Date",
    "Document",
    "DocumentFragment",
    "Element",
    "Error",
    "Event",
    "EventSource",
    "EventTarget",
    "File",
    "FileReader",
    "FormData",
    "HTMLElement",
    "Headers",
    "Image",
    "ImageData",
    "IntersectionObserver",
    "Intl",
    "JSON",
    "KeyboardEvent",
    "MediaRecorder",
    "MessageChannel",
    "MouseEvent",
    "MutationObserver",
    "Node",
    "Notification",
    "Number",
    "Object",
    "Path2D",
    "PerformanceObserver",
    "PointerEvent",
    "Promise",
    "RTCPeerConnection",
    "Range",
    "RangeError",
    "RegExp",
    "Request",
    "ResizeObserver",
    "Response",
    "SVGElement",
    "ShadowRoot",
    "SpeechSynthesisUtterance",
    "String",
    "Symbol",
    "Text",
    "TextDecoder",
    "TextEncoder",
    "TypeError",
    "URL",
    "URLSearchParams",
    "Uint8Array",
    "WeakMap",
    "WeakRef",
    "WeakSet",
    "WebSocket",
    "Worker",
    "alert",
    "atob",
    "btoa",
    "caches",
    "confirm",
    "console",
    "crypto",
    "customElements",
    "decodeURIComponent",
    "document",
    "encodeURIComponent",
    "fetch",
    "getComputedStyle",
    "globalThis",
    "history",
    "indexedDB",
    "isSecureContext",
    "localStorage",
    "location",
    "matchMedia",
    "navigator",
    "performance",
    "process",
    "queueMicrotask",
    "screen",
    "self",
    "sessionStorage",
    "structuredClone",
    "window",
];

/// Names declared at the top of the runtime, which shares the module with the
/// program.
fn runtime_names() -> &'static HashSet<&'static str> {
    static NAMES: std::sync::OnceLock<HashSet<&'static str>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        WEB_RUNTIME_PREAMBLE
            .lines()
            .filter_map(|line| {
                let rest = line.strip_prefix("export ").unwrap_or(line);
                let rest = rest.strip_prefix("async ").unwrap_or(rest);
                let rest = ["function ", "const ", "let ", "class "]
                    .iter()
                    .find_map(|keyword| rest.strip_prefix(keyword))?;
                rest.trim_start_matches(['*', ' '])
                    .split(|character: char| {
                        !(character.is_ascii_alphanumeric() || character == '_' || character == '$')
                    })
                    .next()
            })
            .filter(|name| !name.is_empty())
            .collect()
    })
}

fn declared_name(item: &Item) -> Option<&str> {
    match item {
        Item::FnDecl { name, .. }
        | Item::EnumDecl { name, .. }
        | Item::BehaviorInterfaceDecl { name, .. } => Some(name),
        Item::Stmt(statement) => match &statement.kind {
            StmtKind::VarDecl { name, .. } => Some(name),
            _ => None,
        },
        Item::InterfaceDecl { .. } | Item::TypeAlias { .. } => None,
    }
}

/// Declarations of each module that need another name, because the runtime or
/// the browser already uses theirs.
pub(super) fn taken_names(program: &Program) -> Vec<(std::ops::Range<usize>, HashSet<String>)> {
    let taken = |name: &str| runtime_names().contains(name) || BROWSER_GLOBALS.contains(&name);
    let mut everywhere = program
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| Some((index, declared_name(item)?)))
        .filter(|(_, name)| taken(name))
        .collect::<Vec<_>>();
    everywhere.dedup();
    if program.module_graph.is_empty() {
        let names = everywhere
            .iter()
            .map(|(_, name)| (*name).to_string())
            .collect();
        return vec![(0..program.items.len(), names)];
    }
    program
        .module_graph
        .iter()
        .map(|module| {
            let names = everywhere
                .iter()
                .filter(|(index, name)| {
                    module.item_range.contains(index)
                        || module.imports.iter().any(|import| {
                            !import.source.starts_with("tyrus:")
                                && import.imported_targets.iter().any(|target| target == name)
                        })
                })
                .map(|(_, name)| (*name).to_string())
                .collect();
            (module.item_range.clone(), names)
        })
        .collect()
}

impl WebEmitter {
    /// The name a variable of the program has in the generated module.
    pub(super) fn js_name(&self, name: &str) -> String {
        if RESERVED_NAMES.contains(&name) || self.renamed.contains(name) {
            return format!("{name}$");
        }
        name.replace('#', "$")
    }

    pub(super) fn next_temporary(&self) -> usize {
        let id = self.temporary_id.get();
        self.temporary_id.set(id + 1);
        id
    }

    pub(super) fn enter(&self, flow: Flow) {
        self.flow.borrow_mut().push(flow);
    }

    pub(super) fn leave(&self) -> Option<Flow> {
        self.flow.borrow_mut().pop()
    }

    pub(super) fn record_await(&self) {
        for flow in self.flow.borrow_mut().iter_mut().rev() {
            match flow {
                Flow::Function { .. } => return,
                Flow::Value { awaits }
                | Flow::Loop {
                    value: true,
                    awaits,
                    ..
                } => *awaits = true,
                Flow::Loop { .. } | Flow::Switch | Flow::Finalizers(_) => {}
            }
        }
    }

    /// Marks that something inside an expression returns from the function.
    pub(super) fn record_exit(&self) {
        for flow in self.flow.borrow_mut().iter_mut().rev() {
            if let Flow::Function { exits, .. } = flow {
                *exits = true;
                return;
            }
        }
    }

    pub(super) fn return_statement(&self, value: Option<String>) -> String {
        let mut value = value;
        let mut direct = true;
        for flow in self.flow.borrow().iter().rev() {
            match flow {
                Flow::Function { .. } => break,
                Flow::Value { .. } | Flow::Loop { value: true, .. } => direct = false,
                Flow::Finalizers(scope) if direct => {
                    value = value.map(|value| format!("{scope}.leave({value})"));
                }
                _ => {}
            }
        }
        if direct {
            return value.map_or_else(|| "return;".to_string(), |value| format!("return {value};"));
        }
        self.record_exit();
        format!(
            "__tyrus_js_exit(\"return\", {});",
            value.as_deref().unwrap_or("undefined")
        )
    }

    pub(super) fn break_statement(&self, value: Option<String>) -> String {
        self.jump_statement("break", value)
    }

    pub(super) fn continue_statement(&self) -> String {
        self.jump_statement("continue", None)
    }

    fn jump_statement(&self, kind: &str, value: Option<String>) -> String {
        let mut crossed = false;
        for flow in self.flow.borrow_mut().iter_mut().rev() {
            match flow {
                Flow::Function { .. } => break,
                Flow::Value { .. } => crossed = true,
                Flow::Switch if kind == "break" && !crossed => return "break;".to_string(),
                Flow::Loop {
                    value: is_value,
                    jumps,
                    ..
                } => {
                    if crossed {
                        *jumps = true;
                        break;
                    }
                    if *is_value && kind == "break" {
                        return value.map_or_else(
                            || "return;".to_string(),
                            |value| format!("return {value};"),
                        );
                    }
                    return format!("{kind};");
                }
                Flow::Switch | Flow::Finalizers(_) => {}
            }
        }
        format!(
            "__tyrus_js_exit(\"{kind}\", {});",
            value.as_deref().unwrap_or("undefined")
        )
    }

    /// What the end of an `onfail` handler does with the error in `name`.
    pub(super) fn unhandled_failure_statement(&self, name: &str) -> String {
        let failure = self
            .flow
            .borrow()
            .iter()
            .rev()
            .find_map(|flow| match flow {
                Flow::Function { failure, .. } => Some(*failure),
                _ => None,
            })
            .unwrap_or(UnhandledFailure::Returns);
        match failure {
            UnhandledFailure::Returns => self.return_statement(None),
            UnhandledFailure::ReturnsError => {
                self.return_statement(Some(format!("{{ tag: 1, error: {name} }}")))
            }
            UnhandledFailure::Throws => format!("throw {name};"),
        }
    }

    /// Writes the body of a function, and catches what leaves it from inside
    /// an expression.
    pub(super) fn emit_function_body(
        &mut self,
        body: &[Stmt],
        indent: &str,
        failure: UnhandledFailure,
    ) {
        let start = self.output.len();
        self.enter(Flow::Function {
            exits: false,
            failure,
        });
        self.emit_block(body, indent);
        if let Some(Flow::Function { exits: true, .. }) = self.leave() {
            self.insert_with_source_shift(start, &format!("{indent}try {{\n"));
            self.output.push_str(&format!(
                "{indent}}} catch (__tyrus_exit) {{ return __tyrus_js_exited(__tyrus_exit, \"return\"); }}\n"
            ));
        }
    }

    /// Writes the body of a loop, after its opening brace.
    pub(super) fn emit_loop_body(&mut self, body: &[Stmt], indent: &str, value: bool) -> bool {
        let start = self.output.len();
        self.enter(Flow::Loop {
            value,
            awaits: false,
            jumps: false,
        });
        self.emit_block(body, indent);
        let Some(Flow::Loop { awaits, jumps, .. }) = self.leave() else {
            return false;
        };
        if jumps {
            self.insert_with_source_shift(start, &format!("{indent}try {{\n"));
            let leaves = if value {
                "return __tyrus_exit.value"
            } else {
                "break"
            };
            self.output.push_str(&format!(
                "{indent}}} catch (__tyrus_exit) {{\n{indent}  if (__tyrus_js_left(__tyrus_exit, \"break\")) {leaves};\n{indent}  if (!__tyrus_js_left(__tyrus_exit, \"continue\")) throw __tyrus_exit;\n{indent}}}\n"
            ));
        }
        awaits
    }

    /// Statements whose last expression is a value, as an expression.
    pub(super) fn emit_value_block(&mut self, body: &[Stmt]) -> String {
        if let [
            Stmt {
                kind: StmtKind::Expr(value),
                ..
            },
        ] = body
        {
            return self.emit_expr_to_string(value);
        }
        let mut nested = self.clone_context();
        nested.enter(Flow::Value { awaits: false });
        if let Some((last, rest)) = body.split_last()
            && let StmtKind::Expr(value) = &last.kind
        {
            nested.emit_block_with_value(rest, value, "  ");
        } else {
            nested.emit_block(body, "  ");
        }
        let awaits = matches!(nested.leave(), Some(Flow::Value { awaits: true }));
        called_on_the_spot(&nested.output, awaits)
    }

    /// Remembers the names in scope and forgets what `declare` adds to them.
    pub(super) fn scoped(&mut self, declare: impl FnOnce(&mut Self)) {
        let signals = self.signals.clone();
        let router_views = self.router_views.clone();
        let resources = self.resources.clone();
        let setters = self.signal_setters.clone();
        declare(self);
        self.signals = signals;
        self.router_views = router_views;
        self.resources = resources;
        self.signal_setters = setters;
    }

    /// A new binding hides whatever its name meant outside.
    pub(super) fn declare(&mut self, name: &str) {
        self.signals.remove(name);
        self.router_views.remove(name);
        self.resources.remove(name);
        self.signal_setters
            .retain(|(signal, setter)| signal != name && setter != name);
    }
}

pub(super) fn called_on_the_spot(body: &str, awaits: bool) -> String {
    if awaits {
        format!("(await (async () => {{\n{body}}})())")
    } else {
        format!("(() => {{\n{body}}})()")
    }
}
