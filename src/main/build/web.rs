use super::source_map::{self, Mapping as WebSourceMapping};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use tyrus_core::ast::*;
use tyrus_core::span::Span;

#[path = "web/css.rs"]
mod css;
#[path = "web/lucide.rs"]
mod lucide;
#[path = "web/lucide_download.rs"]
mod lucide_download;
use css::{ComponentStyle, discover_component_styles};
use lucide::{emit_svg_elements, parse_lucide_svg};

const WEB_RUNTIME_PREAMBLE: &str = include_str!("web/runtime.js");

fn web_runtime_preamble_with_devtools() -> String {
    web_runtime_preamble_with_devtools_source(WEB_RUNTIME_PREAMBLE)
}

fn web_runtime_preamble_with_devtools_source(runtime: &str) -> String {
    // Git may check this source out with CRLF on Windows. Normalize before
    // applying the source instrumentation below, whose anchors use LF.
    let normalized_runtime = runtime.replace("\r\n", "\n");
    let mut source = normalized_runtime.replace(
        "const __tyrus_signal_registry = new Set();",
        r#"const __tyrus_signal_registry = new Set();
const __tyrus_debug_data = { nextId: 0, signals: new Map(), effects: new Map(), owners: new Map(), resources: new Map(), timeline: [] };
let __tyrus_debug_signal_kind = "signal";
let __tyrus_debug_current_computed = null;
function __tyrus_debug_location() {
    const stack = new Error().stack;
    if (typeof stack !== "string") return null;
    const frame = stack.split("\n").slice(3).find(line => /:\d+:\d+\)?$/.test(line.trim()));
    if (!frame) return null;
    const match = frame.trim().match(/(?:\(|@)?([^()@]+):(\d+):(\d+)\)?$/);
    if (!match) return null;
    let file = match[1].trim().replace(/^at\s+/, "").replace(/^async\s+/, "");
    try {
        const url = new URL(file, typeof window === "undefined" ? "http://localhost/" : window.location.href);
        file = url.pathname;
    } catch {}
    return { file, line: Number(match[2]), column: Number(match[3]) };
}
function __tyrus_debug_value(value) {
    if (typeof value === "string") return `[string: ${value.length} characters]`;
    if (typeof value === "number" || typeof value === "boolean" || value === null) return value;
    if (Array.isArray(value)) return `[array: ${value.length} items]`;
    if (typeof value === "function") return "[function]";
    if (typeof value === "object") return "[object]";
    return `[${typeof value}]`;
}
function __tyrus_debug_event(type, details = {}) {
    __tyrus_debug_data.timeline.push({ id: ++__tyrus_debug_data.nextId, type, time: Date.now(), route: typeof window === "undefined" ? "" : window.location.pathname, ...details });
    if (__tyrus_debug_data.timeline.length > 500) __tyrus_debug_data.timeline.shift();
}
function __tyrus_debug_resolve_location(location) {
    if (!location || !location.file) return location;
    const file = location.file.replace(/^\/+/, "");
    const fileParts = file.split("/");
    const relativeFile = fileParts.slice(-2).join("/");
    const maps = typeof window === "undefined" ? null : window.__TYRUS_WEB_SOURCE_MAPS__;
    const mappings = maps && (maps[file] || maps[relativeFile] || maps[fileParts.pop()]);
    if (!Array.isArray(mappings)) return location;
    const line = location.line - 1;
    const column = location.column - 1;
    let selected = null;
    for (const mapping of mappings) {
        if (mapping.generatedLine > line || (mapping.generatedLine === line && mapping.generatedColumn > column)) break;
        selected = mapping;
    }
    if (!selected) return location;
    return { file: selected.source, line: selected.sourceLine + 1, column: selected.sourceColumn + 1, generated: location };
}
function __tyrus_debug_snapshot() {
    const recentUpdates = __tyrus_debug_data.timeline.filter(event => event.type === "signal-update" && Date.now() - event.time < 100).length;
    const warnings = [];
    if (recentUpdates > 80) warnings.push("Possible reactive update loop: more than 80 signal updates in 100 ms.");
    for (const effect of __tyrus_debug_data.effects.values()) if (!__tyrus_debug_data.owners.has(effect.owner)) warnings.push(`Effect #${effect.id} has no active owner.`);
    return {
        route: typeof window === "undefined" ? "" : window.location.pathname,
        signals: Array.from(__tyrus_debug_data.signals.values(), signal => ({ ...signal, location: __tyrus_debug_resolve_location(signal.location) })),
        effects: Array.from(__tyrus_debug_data.effects.values()).filter(effect => effect.active).map(effect => ({ ...effect, location: __tyrus_debug_resolve_location(effect.location) })),
        owners: Array.from(__tyrus_debug_data.owners.values()).filter(owner => !owner.disposed),
        resources: Array.from(__tyrus_debug_data.resources.values()),
        warnings,
        timeline: __tyrus_debug_data.timeline.map(event => event.location ? { ...event, location: __tyrus_debug_resolve_location(event.location) } : event)
    };
}
if (typeof window !== "undefined") window.__TYRUS_WEB_DEVTOOLS__ = { snapshot: __tyrus_debug_snapshot };"#,
    );
    source = source.replace(
        "const owner = { parent, children: new Set(), cleanups: [], disposed: false };",
        r#"const owner = { parent, children: new Set(), cleanups: [], disposed: false };
    owner.debugId = ++__tyrus_debug_data.nextId;
    __tyrus_debug_data.owners.set(owner.debugId, { id: owner.debugId, disposed: false, parent: parent?.debugId || null, route: typeof window === "undefined" ? "" : window.location.pathname });
    __tyrus_debug_event("owner-create", { owner: owner.debugId });"#,
    );
    source = source.replace(
        "owner.disposed = true;",
        "owner.disposed = true;\n    const debugOwner = __tyrus_debug_data.owners.get(owner.debugId);\n    if (debugOwner) debugOwner.disposed = true;\n    __tyrus_debug_event(\"owner-dispose\", { owner: owner.debugId });\n    __tyrus_debug_data.owners.delete(owner.debugId);",
    );
    source = source.replace(
        "const subscribers = new Set();\n    const read = () => {",
        r#"const subscribers = new Set();
    const debugId = ++__tyrus_debug_data.nextId;
    const debugRecord = { id: debugId, kind: __tyrus_debug_signal_kind, value: __tyrus_debug_value(initial), dependencies: [], owner: currentOwner?.debugId || null, route: typeof window === "undefined" ? "" : window.location.pathname, location: __tyrus_debug_location() };
    __tyrus_debug_data.signals.set(debugId, debugRecord);
    __tyrus_debug_event("signal-create", { signal: debugId, kind: debugRecord.kind });
    const read = () => {"#,
    );
    source = source.replace(
        "currentEffect.dependencies.add(subscribers);",
        "currentEffect.dependencies.add(subscribers);\n            if (currentEffect.debugDependencies) currentEffect.debugDependencies.add(debugId);",
    );
    source = source.replace(
        "const writeValue = (nextVal) => {",
        "read.__tyrusDebugId = debugId;\n    const writeValue = (nextVal) => {\n        if (nextVal === value && debugRecord.kind === \"computed\") __tyrus_debug_event(\"computed-unchanged\", { signal: debugId });",
    );
    source = source.replace(
        "value = nextVal;",
        "const previousValue = value;\n            value = nextVal;\n            debugRecord.value = __tyrus_debug_value(nextVal);\n            __tyrus_debug_event(\"signal-update\", { signal: debugId, previous: __tyrus_debug_value(previousValue), value: debugRecord.value });",
    );
    source = source.replace(
        "export function computed(fn) {\n    const [val, setVal] = signal(undefined);\n    effect(() => {\n        setVal(fn());\n    });\n    return val;\n}",
        "export function computed(fn) {\n    const previousKind = __tyrus_debug_signal_kind;\n    const previousComputed = __tyrus_debug_current_computed;\n    __tyrus_debug_signal_kind = \"computed\";\n    const [val, setVal] = signal(undefined);\n    __tyrus_debug_signal_kind = previousKind;\n    __tyrus_debug_current_computed = val.__tyrusDebugId;\n    effect(() => { setVal(fn()); });\n    __tyrus_debug_current_computed = previousComputed;\n    return val;\n}",
    );
    source = source.replace(
        "const computation = { dependencies: new Set(), owner: null, run: null, disposed: false };",
        r#"const computation = { dependencies: new Set(), owner: null, run: null, disposed: false, debugId: ++__tyrus_debug_data.nextId, debugDependencies: new Set() };
    __tyrus_debug_data.effects.set(computation.debugId, { id: computation.debugId, active: true, runs: 0, durationMs: 0, dependencies: [], owner: lifetime.debugId, computedSignal: __tyrus_debug_current_computed, route: typeof window === "undefined" ? "" : window.location.pathname, location: __tyrus_debug_location() });
    __tyrus_debug_event("effect-create", { effect: computation.debugId });"#,
    );
    source = source.replace(
        "computation.disposed = true;",
        "computation.disposed = true;\n        __tyrus_debug_data.effects.delete(computation.debugId);\n        __tyrus_debug_event(\"effect-dispose\", { effect: computation.debugId });",
    );
    source = source.replace(
        "currentEffect = computation;\n        currentOwner = computation.owner;\n        try {",
        "currentEffect = computation;\n        currentOwner = computation.owner;\n        computation.debugDependencies.clear();\n        const debugStarted = Date.now();\n        try {",
    );
    source = source.replace(
        "currentOwner.cleanups.push(() => __tyrus_signal_registry.delete(read));",
        "currentOwner.cleanups.push(() => { __tyrus_signal_registry.delete(read); __tyrus_debug_data.signals.delete(debugId); __tyrus_debug_event(\"signal-dispose\", { signal: debugId }); });",
    );
    if let (Some(start), Some(end)) = (
        source.find("export function resource(fetcher, initial) {"),
        source.find("const __tyrusWebOk ="),
    ) {
        let mut resource_source = source[start..end].to_string();
        resource_source = resource_source.replace(
            "let active = true;",
            "let active = true;\n    const debugResourceId = ++__tyrus_debug_data.nextId;\n    const debugResource = { id: debugResourceId, status: \"pending\", value: __tyrus_debug_value(initial), owner: owner?.debugId || null };\n    __tyrus_debug_data.resources.set(debugResourceId, debugResource);\n    __tyrus_debug_event(\"resource-create\", { resource: debugResourceId });",
        );
        resource_source = resource_source.replace(
            "active = false;",
            "active = false;\n            __tyrus_debug_data.resources.delete(debugResourceId);\n            __tyrus_debug_event(\"resource-dispose\", { resource: debugResourceId });",
        );
        for status in ["pending", "success", "error"] {
            resource_source = resource_source.replace(
                &format!("setStatus(\"{status}\");"),
                &format!("setStatus(\"{status}\"); debugResource.status = \"{status}\"; __tyrus_debug_event(\"resource-status\", {{ resource: debugResourceId, status: debugResource.status }});"),
            );
        }
        resource_source = resource_source.replace(
            "setData(value);",
            "setData(value); debugResource.value = __tyrus_debug_value(value);",
        );
        source.replace_range(start..end, &resource_source);
    }
    source = source.replace(
        "const componentOwner = createOwner(currentOwner);",
        "const componentOwner = createOwner(currentOwner);\n        const debugComponent = __tyrus_debug_data.owners.get(componentOwner.debugId);\n        if (debugComponent) debugComponent.label = vnode.tag.name || \"anonymous component\";",
    );
    source = source.replace(
        "currentEffect = prevEffect;\n            currentOwner = prevOwner;",
        r#"const debugEffect = __tyrus_debug_data.effects.get(computation.debugId);
            if (debugEffect) {
                const nextDependencies = Array.from(computation.debugDependencies);
                if (debugEffect.runs > 0 && (debugEffect.dependencies.length !== nextDependencies.length || debugEffect.dependencies.some(id => !nextDependencies.includes(id)))) {
                    __tyrus_debug_event("dynamic-dependencies", { effect: computation.debugId, previous: debugEffect.dependencies, current: nextDependencies });
                }
                debugEffect.runs += 1;
                debugEffect.durationMs = Date.now() - debugStarted;
                debugEffect.dependencies = nextDependencies;
            }
            __tyrus_debug_event("effect-run", { effect: computation.debugId, durationMs: Date.now() - debugStarted, dependencies: Array.from(computation.debugDependencies), location: debugEffect?.location || null });
            currentEffect = prevEffect;
            currentOwner = prevOwner;"#,
    );
    source
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebChunk {
    pub file_name: String,
    pub css_file_name: Option<String>,
    pub css_source: Option<String>,
    pub module_path: String,
    pub export_name: String,
    pub symbol: String,
    pub source: String,
    pub source_map: Option<String>,
}

#[derive(Debug, Clone)]
pub struct WebBundle {
    pub app_js: String,
    pub css: String,
    pub chunks: Vec<WebChunk>,
    pub source_map: Option<String>,
}

fn attach_source_map(
    output: &mut String,
    file_key: &str,
    map_url: &str,
    source_map_json: &str,
) -> Result<(), String> {
    let source_map: serde_json::Value = serde_json::from_str(source_map_json)
        .map_err(|error| format!("internal: generated source map is invalid: {error}"))?;
    let mappings =
        serde_json::to_string(source_map.get("x_tyrusMappings").ok_or_else(|| {
            "internal: generated source map has no Tyrus mapping table".to_string()
        })?)
        .map_err(|error| format!("internal: could not encode source map table: {error}"))?;
    let file_key = serde_json::to_string(file_key)
        .map_err(|error| format!("internal: could not encode source map filename: {error}"))?;
    output.push_str(&format!(
        "\nif (typeof window !== \"undefined\") {{ window.__TYRUS_WEB_SOURCE_MAPS__ ||= Object.create(null); window.__TYRUS_WEB_SOURCE_MAPS__[{file_key}] = {mappings}; }}\n//# sourceMappingURL={map_url}\n"
    ));
    Ok(())
}

#[cfg(test)]
pub fn emit_web_bundle(
    program: &Program,
    project_dir: &Path,
    public_env: &[(String, Expr)],
) -> Result<(String, String), String> {
    let bundle = emit_web_bundle_with_chunks(program, project_dir, public_env)?;
    Ok((bundle.app_js, bundle.css))
}

#[cfg(test)]
pub fn emit_web_bundle_with_chunks(
    program: &Program,
    project_dir: &Path,
    public_env: &[(String, Expr)],
) -> Result<WebBundle, String> {
    emit_web_bundle_with_devtools(program, project_dir, public_env, false)
}

pub fn emit_web_bundle_with_devtools(
    program: &Program,
    project_dir: &Path,
    public_env: &[(String, Expr)],
    devtools: bool,
) -> Result<WebBundle, String> {
    let lucide_svgs = load_requested_lucide_icons(program)?;
    emit_web_bundle_with_assets(program, project_dir, public_env, devtools, lucide_svgs)
}

fn load_requested_lucide_icons(program: &Program) -> Result<HashMap<String, String>, String> {
    let slugs = program
        .module_graph
        .iter()
        .flat_map(|module| &module.imports)
        .filter(|import| import.source == "tyrus:icons/lucide")
        .flat_map(|import| &import.imported_targets)
        .filter_map(|target| {
            target
                .strip_prefix("__tyrus_module_lucide_")
                .map(|slug| slug.replace('_', "-"))
        })
        .collect::<HashSet<_>>();
    if slugs.is_empty() {
        return Ok(HashMap::new());
    }
    lucide_download::load_icons(slugs)
}

fn emit_web_bundle_with_assets(
    program: &Program,
    project_dir: &Path,
    public_env: &[(String, Expr)],
    devtools: bool,
    lucide_svgs: HashMap<String, String>,
) -> Result<WebBundle, String> {
    let mut parsed_lucide_svgs = HashMap::with_capacity(lucide_svgs.len());
    for (slug, svg) in lucide_svgs {
        let elements = parse_lucide_svg(&svg)
            .map_err(|error| format!("Lucide icon `{slug}` failed SVG validation: {error}"))?;
        parsed_lucide_svgs.insert(slug, elements);
    }
    for import in program
        .module_graph
        .iter()
        .flat_map(|module| &module.imports)
        .filter(|import| import.source == "tyrus:icons/lucide")
    {
        for target in &import.imported_targets {
            let Some(slug) = target
                .strip_prefix("__tyrus_module_lucide_")
                .map(|slug| slug.replace('_', "-"))
            else {
                continue;
            };
            if !parsed_lucide_svgs.contains_key(&slug) {
                return Err(format!(
                    "internal: Lucide icon `{slug}` was imported but no verified SVG asset was prepared"
                ));
            }
        }
    }
    let src_dir = project_dir.join("src");
    let component_styles = discover_component_styles(project_dir)?;
    let mut ordered_styles = component_styles.iter().collect::<Vec<_>>();
    ordered_styles.sort_by(|left, right| left.0.cmp(right.0));
    let all_scoped_css = ordered_styles
        .iter()
        .map(|(_, style)| style.css.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    let global_css = std::fs::read_to_string(project_dir.join("style.css"))
        .or_else(|_| std::fs::read_to_string(src_dir.join("style.css")))
        .unwrap_or_default();

    let combined_css = combine_web_css(&global_css, &all_scoped_css);

    let public_env = public_env
        .iter()
        .map(|(name, value)| {
            emit_env_literal(value)
                .map(|literal| (name.clone(), literal))
                .ok_or_else(|| {
                    format!("internal: public environment variable `{name}` is not a literal")
                })
        })
        .collect::<Result<HashMap<_, _>, _>>()?;
    let mut emitter = WebEmitter::new(
        component_styles.clone(),
        all_scoped_css.clone(),
        public_env.clone(),
        project_dir,
    );
    emitter.lucide_svgs = parsed_lucide_svgs.clone();
    emitter.emit_program(program);
    if emitter.output.contains("__TYRUS_PRIVATE_ENV_ACCESS__") {
        return Err("browser code cannot access private `process.env` variables; expose only variables prefixed with `TYRUS_PUBLIC_`".to_string());
    }

    let mut chunk_modules = Vec::<(usize, String, String, String)>::new();
    for module in &program.module_graph {
        for exported in &module.exports {
            if exported.name == tyrus_core::ast::DEFAULT_EXPORT || exported.target.is_empty() {
                continue;
            }
            let route_getter = format!("get component() {{ return {}; }}", exported.target);
            if emitter.output.contains(&route_getter) {
                chunk_modules.push((
                    module.item_range.start,
                    module.path.clone(),
                    exported.name.clone(),
                    exported.target.clone(),
                ));
                break;
            }
        }
    }
    chunk_modules.sort_by(|left, right| left.1.cmp(&right.1));
    chunk_modules.dedup_by(|left, right| left.1 == right.1);

    if chunk_modules.is_empty() {
        if devtools {
            let mut dev_emitter =
                WebEmitter::new(component_styles, all_scoped_css, public_env, project_dir);
            dev_emitter.lucide_svgs = parsed_lucide_svgs;
            dev_emitter.devtools = true;
            dev_emitter.source_maps = true;
            dev_emitter.emit_program(program);
            let source_map = source_map::build("app.js", project_dir, &dev_emitter.source_mappings);
            let mut app_js = dev_emitter.output;
            if let Some(source_map) = &source_map {
                attach_source_map(&mut app_js, "app.js", "app.js.map", source_map)?;
            }
            return Ok(WebBundle {
                app_js,
                css: combined_css,
                chunks: Vec::new(),
                source_map,
            });
        }
        return Ok(WebBundle {
            app_js: emitter.output,
            css: combined_css,
            chunks: Vec::new(),
            source_map: None,
        });
    }

    let route_style_keys = chunk_modules
        .iter()
        .map(|(_, module_path, _, _)| module_path.as_str())
        .filter(|module_path| component_styles.contains_key(*module_path))
        .collect::<HashSet<_>>();
    let mut app_styles = component_styles
        .iter()
        .filter(|(module_path, _)| !route_style_keys.contains(module_path.as_str()))
        .collect::<Vec<_>>();
    app_styles.sort_by(|left, right| left.0.cmp(right.0));
    let app_scoped_css = app_styles
        .iter()
        .map(|(_, style)| style.css.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let app_css = combine_web_css(&global_css, &app_scoped_css);

    let moved_ranges = chunk_modules
        .iter()
        .filter_map(|(start, path, _, _)| {
            program
                .module_graph
                .iter()
                .find(|module| module.path == *path)
                .map(|module| (*start, module.item_range.clone()))
        })
        .collect::<Vec<_>>();
    let mut app_program = program.clone();
    let retained_indices: Vec<usize> = program
        .items
        .iter()
        .enumerate()
        .filter(|(index, _)| !moved_ranges.iter().any(|(_, range)| range.contains(index)))
        .map(|(index, _)| index)
        .collect();
    app_program.items = retained_indices
        .iter()
        .filter_map(|index| program.items.get(*index).cloned())
        .collect();
    for module in &mut app_program.module_graph {
        let start = retained_indices
            .iter()
            .take_while(|index| **index < module.item_range.start)
            .count();
        let end = retained_indices
            .iter()
            .take_while(|index| **index < module.item_range.end)
            .count();
        module.item_range = start..end;
    }
    let mut app_emitter = WebEmitter::new(
        component_styles.clone(),
        app_scoped_css,
        public_env.clone(),
        project_dir,
    );
    app_emitter.lucide_svgs = parsed_lucide_svgs.clone();
    app_emitter.devtools = devtools;
    app_emitter.source_maps = devtools;
    app_emitter.emit_program(&app_program);

    let mut chunks = Vec::new();
    let mut app_exports = Vec::<String>::new();
    let moved_chunk_files = chunk_modules
        .iter()
        .map(|(_, path, export, symbol)| {
            let source = web_route_module_source(project_dir, program, path);
            (
                symbol.clone(),
                (web_chunk_file_name(path, export, &source), path.clone()),
            )
        })
        .collect::<HashMap<_, _>>();
    let mut chunk_source_mappings = HashMap::<String, (Vec<WebSourceMapping>, usize, usize)>::new();
    for (_, module_path, export_name, symbol) in chunk_modules {
        let Some(module) = program
            .module_graph
            .iter()
            .find(|module| module.path == module_path)
        else {
            continue;
        };
        let mut chunk_program = program.clone();
        chunk_program.items = module
            .item_range
            .clone()
            .filter_map(|index| program.items.get(index).cloned())
            .collect();
        let mut chunk_module = module.clone();
        chunk_module.item_range = 0..chunk_program.items.len();
        chunk_program.module_graph = vec![chunk_module];
        chunk_program.exports.clear();
        let mut chunk_emitter = WebEmitter::new(
            component_styles.clone(),
            String::new(),
            public_env.clone(),
            project_dir,
        );
        chunk_emitter.lucide_svgs = parsed_lucide_svgs.clone();
        chunk_emitter.algebraic_enums = algebraic_enum_definitions(program);
        chunk_emitter.source_maps = devtools;
        chunk_emitter.emit_program(&chunk_program);
        let source_mappings = chunk_emitter.source_mappings.clone();
        let Some(body) = chunk_emitter.output.strip_prefix(WEB_RUNTIME_PREAMBLE) else {
            return Err(format!(
                "internal: runtime preamble missing while emitting route chunk `{module_path}`"
            ));
        };
        let runtime_names = web_runtime_export_names();
        let mut app_imports = Vec::<String>::new();
        let mut dependency_imports = Vec::<String>::new();
        for name in &runtime_names {
            if web_contains_identifier(body, name) {
                app_imports.push(name.clone());
            }
        }
        for candidate in program
            .module_graph
            .iter()
            .flat_map(|candidate| candidate.exports.iter())
        {
            if candidate.target == symbol || !web_contains_identifier(body, &candidate.target) {
                continue;
            }
            if let Some((file, dependency_path)) = moved_chunk_files.get(&candidate.target) {
                if dependency_path != &module_path {
                    dependency_imports.push(format!(
                        "import {{ {} }} from \"./{}\";\n",
                        candidate.target, file
                    ));
                }
                continue;
            }
            if web_contains_identifier(&app_emitter.output, &candidate.target) {
                if !app_exports.contains(&candidate.target)
                    && !app_emitter
                        .output
                        .contains(&format!("export const {} =", candidate.target))
                {
                    app_exports.push(candidate.target.clone());
                }
                app_imports.push(candidate.target.clone());
            }
        }
        app_imports.sort();
        app_imports.dedup();
        dependency_imports.sort();
        dependency_imports.dedup();
        let app_import_line = if app_imports.is_empty() {
            String::new()
        } else {
            format!(
                "import {{ {} }} from \"../app.js\";\n",
                app_imports.join(", ")
            )
        };
        let source_prefix = format!("{app_import_line}{}", dependency_imports.concat());
        let removed_source_lines = WEB_RUNTIME_PREAMBLE
            .bytes()
            .filter(|byte| *byte == b'\n')
            .count()
            + 1;
        let added_source_lines = source_prefix.bytes().filter(|byte| *byte == b'\n').count();
        chunk_source_mappings.insert(
            module_path.clone(),
            (source_mappings, removed_source_lines, added_source_lines),
        );
        let module_source = web_route_module_source(project_dir, program, &module_path);
        let file_name = web_chunk_file_name(&module_path, &export_name, &module_source);
        let css_source = component_styles
            .get(&module_path)
            .map(|style| style.css.clone());
        let css_file_name = css_source
            .as_ref()
            .map(|css| web_chunk_css_file_name(&module_path, &export_name, css.as_bytes()));
        let rewritten = app_emitter.output.replace(
            &format!("get component() {{ return {symbol}; }}"),
            &format!(
                "get component() {{ return __tyrus_lazy_{}; }}",
                chunks.len()
            ),
        );
        app_emitter.output = rewritten;
        let source = format!("{source_prefix}{body}\nexport {{ {symbol} as {export_name} }};\n");
        chunks.push(WebChunk {
            file_name,
            css_file_name,
            css_source,
            module_path,
            export_name,
            symbol,
            source,
            source_map: None,
        });
    }
    let chunk_names = chunks
        .iter()
        .map(|chunk| {
            let mut normalized_source = chunk.source.clone();
            for dependency in &chunks {
                let import_path = format!("./{}", dependency.file_name);
                let stable_reference = format!(
                    "./@lazy/{}:{}",
                    dependency.module_path, dependency.export_name
                );
                normalized_source = normalized_source.replace(&import_path, &stable_reference);
            }
            (
                chunk.file_name.clone(),
                web_chunk_file_name(
                    &chunk.module_path,
                    &chunk.export_name,
                    normalized_source.as_bytes(),
                ),
            )
        })
        .collect::<Vec<_>>();
    for chunk in &mut chunks {
        for (old_name, new_name) in &chunk_names {
            chunk.source = chunk
                .source
                .replace(&format!("./{old_name}"), &format!("./{new_name}"));
        }
        if let Some((_, new_name)) = chunk_names
            .iter()
            .find(|(old_name, _)| old_name == &chunk.file_name)
        {
            chunk.file_name = new_name.clone();
        }
    }
    if devtools {
        for chunk in &mut chunks {
            let Some((mappings, removed_lines, added_lines)) =
                chunk_source_mappings.get(&chunk.module_path)
            else {
                continue;
            };
            let adjusted = mappings
                .iter()
                .cloned()
                .map(|mut mapping| {
                    mapping.generated_line =
                        mapping.generated_line.saturating_sub(*removed_lines) + *added_lines;
                    mapping
                })
                .collect::<Vec<_>>();
            let map = source_map::build(&chunk.file_name, project_dir, &adjusted);
            if let Some(map) = &map {
                attach_source_map(
                    &mut chunk.source,
                    &format!("chunks/{}", chunk.file_name),
                    &format!("{}.map", chunk.file_name),
                    map,
                )?;
            }
            chunk.source_map = map;
        }
    }
    if !app_exports.is_empty() {
        app_emitter
            .output
            .push_str(&format!("\nexport {{ {} }};\n", app_exports.join(", ")));
    }
    let mut lazy_proxies = String::new();
    for (index, chunk) in chunks.iter().enumerate() {
        let export = chunk.export_name.as_str();
        let css_load = chunk.css_file_name.as_ref().map_or_else(
            || "Promise.resolve()".to_string(),
            |file| format!("__tyrus_load_chunk_css({file:?})"),
        );
        lazy_proxies.push_str(&format!(r#"
const [__tyrus_lazy_read_{index}, __tyrus_lazy_write_{index}] = signal({{ status: "idle", component: null, error: null }});
let __tyrus_lazy_promise_{index} = null;
const __tyrus_lazy_load_{index} = () => {{
  if (!__tyrus_lazy_promise_{index}) __tyrus_lazy_promise_{index} = Promise.all([import("./chunks/{file}"), {css_load}]).then(([module]) => {{
    const component = module[{export:?}];
    __tyrus_lazy_write_{index}({{ status: "loaded", component, error: null }});
    return component;
  }}).catch((error) => {{
    __tyrus_lazy_promise_{index} = null;
    __tyrus_lazy_write_{index}({{ status: "error", component: null, error }});
    throw error;
  }});
  return __tyrus_lazy_promise_{index};
}};
const __tyrus_lazy_{index} = (props) => {{
  let started = false;
  return () => {{
    const state = __tyrus_lazy_read_{index}();
    if (state.status === "idle" && !started) {{
      started = true;
      __tyrus_lazy_write_{index}({{ status: "loading", component: null, error: null }});
      __tyrus_lazy_load_{index}().catch(() => {{}});
    }}
    if (state.status === "loaded" && state.component) return h(state.component, props || {{}});
    if (state.status === "error") return h("div", {{ role: "alert", class: "tyrus-route-load-error" }}, "Unable to load this page. ", h("button", {{ type: "button", onClick: () => {{ started = false; __tyrus_lazy_write_{index}({{ status: "idle", component: null, error: null }}); }} }}, "Retry"));
    return h("div", {{ role: "status", class: "tyrus-route-loading" }}, "Loading page…");
  }};
}};
__tyrus_lazy_{index}.__tyrusPrefetch = () => {{ __tyrus_lazy_write_{index}({{ status: "loading", component: null, error: null }}); __tyrus_lazy_load_{index}().catch(() => {{}}); }};
"#, file = chunk.file_name));
    }
    if chunks.iter().any(|chunk| chunk.css_file_name.is_some()) {
        let css_loader = r#"
const __tyrus_chunk_css_promises = new Map();
function __tyrus_load_chunk_css(file) {
  if (typeof document === "undefined") return Promise.resolve();
  if (__tyrus_chunk_css_promises.has(file)) return __tyrus_chunk_css_promises.get(file);
  const promise = new Promise((resolve, reject) => {
    const link = document.createElement("link");
    link.rel = "stylesheet";
    link.href = new URL("./chunks/" + file, import.meta.url).href;
    link.dataset.tyrusChunkCss = file;
    link.onload = () => resolve();
    link.onerror = () => { link.remove(); __tyrus_chunk_css_promises.delete(file); reject(new Error("Could not load route stylesheet")); };
    document.head.appendChild(link);
  });
  __tyrus_chunk_css_promises.set(file, promise);
  return promise;
}
"#;
        app_emitter.insert_with_source_shift(0, css_loader);
    }
    if !lazy_proxies.is_empty() {
        let main_call = "if (typeof main === 'function') {\n  main();\n}";
        if let Some(index) = app_emitter.output.find(main_call) {
            app_emitter.insert_with_source_shift(index, &lazy_proxies);
        } else {
            app_emitter.output.push_str(&lazy_proxies);
        }
    }
    let source_map = if devtools {
        source_map::build("app.js", project_dir, &app_emitter.source_mappings)
    } else {
        None
    };
    if let Some(source_map) = &source_map {
        attach_source_map(&mut app_emitter.output, "app.js", "app.js.map", source_map)?;
    }
    Ok(WebBundle {
        app_js: app_emitter.output,
        css: app_css,
        chunks,
        source_map,
    })
}

fn web_contains_identifier(source: &str, identifier: &str) -> bool {
    if identifier.is_empty() {
        return false;
    }
    source.match_indices(identifier).any(|(start, _)| {
        let before = source[..start].chars().next_back();
        let after = source[start + identifier.len()..].chars().next();
        !before.is_some_and(|ch| ch == '_' || ch == '$' || ch.is_ascii_alphanumeric())
            && !after.is_some_and(|ch| ch == '_' || ch == '$' || ch.is_ascii_alphanumeric())
    })
}

fn web_chunk_file_name(module_path: &str, export_name: &str, source: &[u8]) -> String {
    let stem = Path::new(module_path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("route");
    let key = format!("{module_path}:{export_name}");
    let hash = key
        .bytes()
        .chain(source.iter().copied())
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        });
    format!("{stem}-{hash:016x}.js")
}

fn web_chunk_css_file_name(module_path: &str, export_name: &str, css: &[u8]) -> String {
    web_chunk_file_name(module_path, &format!("{export_name}-style"), css).replace(".js", ".css")
}

fn combine_web_css(global_css: &str, scoped_css: &str) -> String {
    match (global_css.trim().is_empty(), scoped_css.trim().is_empty()) {
        (true, _) => scoped_css.to_string(),
        (_, true) => global_css.to_string(),
        _ => format!("{global_css}\n\n{scoped_css}"),
    }
}

fn web_route_module_source(project_dir: &Path, program: &Program, module_path: &str) -> Vec<u8> {
    if let Ok(source) = std::fs::read(project_dir.join(module_path)) {
        return source;
    }
    program
        .module_graph
        .iter()
        .find(|module| module.path == module_path)
        .map(|module| {
            module
                .item_range
                .clone()
                .filter_map(|index| program.items.get(index))
                .map(|item| format!("{item:?}"))
                .collect::<Vec<_>>()
                .join("\n")
                .into_bytes()
        })
        .unwrap_or_default()
}

fn web_runtime_export_names() -> Vec<String> {
    WEB_RUNTIME_PREAMBLE
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("export ")?;
            let rest = rest
                .strip_prefix("function ")
                .or_else(|| rest.strip_prefix("async function "))
                .or_else(|| rest.strip_prefix("const "))?;
            Some(rest.split(['(', '=', ' ', '{']).next()?.trim().to_string())
        })
        .filter(|name| !name.is_empty())
        .collect()
}

#[cfg(test)]
pub fn emit_module_graph_manifest(program: &Program) -> Result<String, String> {
    emit_module_graph_manifest_with_chunks(program, &[])
}

pub fn emit_module_graph_manifest_with_chunks(
    program: &Program,
    chunks: &[WebChunk],
) -> Result<String, String> {
    let mut modules = program.module_graph.iter().collect::<Vec<_>>();
    modules.sort_by(|left, right| left.path.cmp(&right.path));
    let manifest = serde_json::json!({
        "version": 3,
        "entry": "app.js",
        "dynamicImports": chunks.iter().map(|chunk| serde_json::json!({
            "from": "app.js",
            "to": chunk.module_path,
            "file": format!("chunks/{}", chunk.file_name),
            "css": chunk.css_file_name.as_ref().map(|file| format!("chunks/{file}"))
        })).collect::<Vec<_>>(),
        "lazyChunks": chunks.iter().map(|chunk| serde_json::json!({
            "file": format!("chunks/{}", chunk.file_name),
            "module": chunk.module_path,
            "export": chunk.export_name,
            "symbol": chunk.symbol,
            "css": chunk.css_file_name.as_ref().map(|file| format!("chunks/{file}"))
        })).collect::<Vec<_>>(),
        "modules": modules.into_iter().map(|module| {
            let mut imports = module.imports.iter().collect::<Vec<_>>();
            imports.sort_by(|left, right| {
                left.source.cmp(&right.source)
                    .then_with(|| left.resolved_path.cmp(&right.resolved_path))
            });
            serde_json::json!({
                "path": module.path,
                "items": { "start": module.item_range.start, "end": module.item_range.end },
                "imports": imports.into_iter().map(|import| serde_json::json!({
                    "source": import.source,
                    "resolved": import.resolved_path,
                    "typeOnly": import.is_type_only
                })).collect::<Vec<_>>(),
                "exports": module.exports.iter().map(|export| serde_json::json!({
                    "name": export.name,
                    "symbol": export.target
                })).collect::<Vec<_>>()
            })
        }).collect::<Vec<_>>()
    });
    serde_json::to_string_pretty(&manifest)
        .map_err(|error| format!("error: could not serialize web module graph: {error}"))
}

struct WebEmitter {
    output: String,
    signals: HashSet<String>,
    /// Bindings holding a router view from `location()` or `params()`: reading any of their fields
    /// subscribes to navigation, so JSX that reads them must become a reactive slot.
    router_views: HashSet<String>,
    resources: HashSet<String>,
    signal_setters: Vec<(String, String)>,
    exported_names: HashSet<String>,
    component_styles: HashMap<String, ComponentStyle>,
    all_scoped_css: String,
    current_component: Option<String>,
    public_env: HashMap<String, String>,
    devtools: bool,
    source_maps: bool,
    source_root: PathBuf,
    current_source_path: Option<String>,
    source_mappings: Vec<WebSourceMapping>,
    source_cache: HashMap<String, String>,
    lucide_svgs: HashMap<String, Vec<lucide::SvgElement>>,
    temporary_id: Rc<Cell<usize>>,
    algebraic_enums: HashMap<String, Vec<EnumMember>>,
}

fn is_router_view_hook(callee: &str) -> bool {
    matches!(
        tyrus_core::module_loader::original_global_name(callee),
        "location" | "useLocation" | "params" | "useParams"
    )
}

fn emit_env_literal(expr: &Expr) -> Option<String> {
    match expr.kind() {
        ExprKind::StrLit(value) => serde_json::to_string(value).ok(),
        ExprKind::BoolLit(value) => Some(value.to_string()),
        ExprKind::IntLit(value) => Some(value.to_string()),
        ExprKind::FloatLit(value) => Some(value.text().to_string()),
        _ => None,
    }
}

fn is_process_env_expr(expr: &Expr) -> bool {
    matches!(
        expr.kind(),
        ExprKind::FieldAccess { object, field }
            if field == "env" && matches!(object.kind(), ExprKind::Ident(name) if name == "process")
    )
}

fn algebraic_enum_definitions(program: &Program) -> HashMap<String, Vec<EnumMember>> {
    program
        .items
        .iter()
        .filter_map(|item| match item {
            Item::EnumDecl { name, members, .. }
                if members
                    .iter()
                    .any(|member| !matches!(member.payload, EnumPayload::Unit)) =>
            {
                Some((name.clone(), members.clone()))
            }
            _ => None,
        })
        .collect()
}

impl WebEmitter {
    fn new(
        component_styles: HashMap<String, ComponentStyle>,
        all_scoped_css: String,
        public_env: HashMap<String, String>,
        source_root: &Path,
    ) -> Self {
        Self {
            output: String::new(),
            signals: HashSet::new(),
            router_views: HashSet::new(),
            resources: HashSet::new(),
            signal_setters: Vec::new(),
            exported_names: HashSet::new(),
            component_styles,
            all_scoped_css,
            current_component: None,
            public_env,
            devtools: false,
            source_maps: false,
            source_root: source_root.to_path_buf(),
            current_source_path: None,
            source_mappings: Vec::new(),
            source_cache: HashMap::new(),
            lucide_svgs: HashMap::new(),
            temporary_id: Rc::new(Cell::new(0)),
            algebraic_enums: HashMap::new(),
        }
    }

    fn clone_context(&self) -> Self {
        Self {
            output: String::new(),
            signals: self.signals.clone(),
            router_views: self.router_views.clone(),
            resources: self.resources.clone(),
            signal_setters: self.signal_setters.clone(),
            exported_names: self.exported_names.clone(),
            component_styles: self.component_styles.clone(),
            all_scoped_css: self.all_scoped_css.clone(),
            current_component: self.current_component.clone(),
            public_env: self.public_env.clone(),
            devtools: self.devtools,
            source_maps: self.source_maps,
            source_root: self.source_root.clone(),
            current_source_path: self.current_source_path.clone(),
            source_mappings: self.source_mappings.clone(),
            source_cache: self.source_cache.clone(),
            lucide_svgs: self.lucide_svgs.clone(),
            temporary_id: self.temporary_id.clone(),
            algebraic_enums: self.algebraic_enums.clone(),
        }
    }

    fn record_source_mapping(&mut self, span: Span) {
        if !self.source_maps {
            return;
        }
        let Some(source_path) = self.current_source_path.clone() else {
            return;
        };
        if !self.source_cache.contains_key(&source_path) {
            let Ok(source) = std::fs::read_to_string(self.source_root.join(&source_path)) else {
                return;
            };
            self.source_cache.insert(source_path.clone(), source);
        }
        let Some(source) = self.source_cache.get(&source_path) else {
            return;
        };
        let (source_line, source_column) = source_map::source_position(source, span.start);
        let (generated_line, generated_column) =
            source_map::source_position(&self.output, self.output.len());
        self.source_mappings.push(WebSourceMapping {
            generated_line,
            generated_column,
            source: source_path,
            source_line,
            source_column,
        });
    }

    fn insert_with_source_shift(&mut self, index: usize, inserted: &str) {
        let (line, column) = source_map::source_position(&self.output[..index], index);
        let inserted_lines = inserted.bytes().filter(|byte| *byte == b'\n').count();
        for mapping in &mut self.source_mappings {
            if mapping.generated_line > line
                || mapping.generated_line == line && mapping.generated_column >= column
            {
                mapping.generated_line += inserted_lines;
                if inserted_lines == 0 && mapping.generated_line == line {
                    mapping.generated_column += inserted.chars().count();
                }
            }
        }
        self.output.insert_str(index, inserted);
    }

    fn emit_program(&mut self, program: &Program) {
        self.algebraic_enums
            .extend(algebraic_enum_definitions(program));
        if self.devtools {
            self.output.push_str(&web_runtime_preamble_with_devtools());
        } else {
            self.output.push_str(WEB_RUNTIME_PREAMBLE);
        }
        self.output.push('\n');
        self.emit_lucide_components(program);

        for export_decl in &program.exports {
            if let Some(name) = export_decl.exported_name() {
                self.exported_names.insert(name.to_string());
            }
        }

        let mut has_main = false;

        for (index, item) in program.items.iter().enumerate() {
            if let Some(module) = program
                .module_graph
                .iter()
                .find(|module| module.item_range.contains(&index))
            {
                let path = Path::new(&module.path);
                let relative = path.strip_prefix(&self.source_root).unwrap_or(path);
                let normalized = relative.to_string_lossy().replace('\\', "/");
                if !normalized.starts_with("../") && !Path::new(&normalized).is_absolute() {
                    self.current_source_path = Some(normalized);
                }
            }
            self.record_source_mapping(item.span());
            match item {
                Item::InterfaceDecl { .. }
                | Item::BehaviorInterfaceDecl { .. }
                | Item::TypeAlias { .. } => {}

                Item::EnumDecl { name, members, .. } => {
                    self.output
                        .push_str(&format!("export const {name} = Object.freeze({{\n"));
                    let is_algebraic = members
                        .iter()
                        .any(|member| !matches!(member.payload, EnumPayload::Unit));
                    for (i, member) in members.iter().enumerate() {
                        if is_algebraic {
                            match &member.payload {
                                EnumPayload::Unit => self.output.push_str(&format!(
                                    "  {}: Object.freeze({{ tag: {i}, variant: {:?} }}),\n",
                                    member.name, member.name
                                )),
                                EnumPayload::Tuple(_) => self.output.push_str(&format!(
                                    "  {}: (...value) => ({{ tag: {i}, variant: {:?}, value }}),\n",
                                    member.name, member.name
                                )),
                                EnumPayload::Struct(_) => self.output.push_str(&format!(
                                    "  {}: (value) => ({{ tag: {i}, variant: {:?}, value }}),\n",
                                    member.name, member.name
                                )),
                            }
                        } else {
                            let value = match &member.value {
                                Some(expr) => self.emit_expr_to_string(expr),
                                None => i.to_string(),
                            };
                            self.output
                                .push_str(&format!("  {}: {value},\n", member.name));
                        }
                    }
                    self.output.push_str("});\n\n");
                }

                Item::FnDecl {
                    name,
                    is_async,
                    params,
                    body,
                    ..
                } => {
                    if name == "main" {
                        has_main = true;
                    }
                    let is_exported = self.exported_names.contains(name) || name == "main";
                    let prefix = if is_exported { "export " } else { "" };
                    let async_prefix = if *is_async { "async " } else { "" };
                    let param_names: Vec<String> = params
                        .iter()
                        .map(|p| match &p.pattern {
                            ParamPattern::Name(b) => b.clone(),
                            ParamPattern::Array(names) => format!("[{}]", names.join(", ")),
                            ParamPattern::Object(names) => format!("{{ {} }}", names.join(", ")),
                        })
                        .collect();
                    let params_str = param_names.join(", ");
                    self.output.push_str(&format!(
                        "{prefix}const {name} = {async_prefix}({params_str}) => {{\n"
                    ));

                    let prev_comp = self.current_component.clone();
                    let matched_scope = self.current_source_path.as_deref().and_then(|path| {
                        let style = self.component_styles.get(path)?;
                        Some(style.scope_id.clone())
                    });
                    if matched_scope.is_some() {
                        self.current_component = matched_scope;
                    }

                    let outer_signals = self.signals.clone();
                    let outer_router_views = self.router_views.clone();
                    let outer_resources = self.resources.clone();
                    let outer_setters = self.signal_setters.clone();

                    for stmt in body {
                        self.emit_stmt(stmt, "  ");
                    }

                    self.signals = outer_signals;
                    self.router_views = outer_router_views;
                    self.resources = outer_resources;
                    self.signal_setters = outer_setters;
                    self.current_component = prev_comp;

                    self.output.push_str("};\n\n");
                }

                Item::Stmt(stmt) => {
                    self.emit_stmt(stmt, "");
                }
            }
        }

        if !self.all_scoped_css.is_empty() {
            let escaped_css =
                serde_json::to_string(&self.all_scoped_css).unwrap_or_else(|_| "\"\"".to_string());
            self.output.push_str(&format!(
                r#"
if (typeof document !== 'undefined') {{
  const existingStyle = document.querySelector('style[data-tyrus-scoped]');
  if (!existingStyle) {{
    const styleEl = document.createElement('style');
    styleEl.setAttribute('data-tyrus-scoped', '');
    styleEl.textContent = {escaped_css};
    document.head.appendChild(styleEl);
  }}
}}
"#
            ));
        }

        if has_main {
            self.output
                .push_str("\nif (typeof main === 'function') {\n  main();\n}\n");
        }
    }

    fn emit_lucide_components(&mut self, program: &Program) {
        let mut imported_targets = program
            .module_graph
            .iter()
            .filter(|module| !module.item_range.is_empty())
            .flat_map(|module| &module.imports)
            .filter(|import| import.source == "tyrus:icons/lucide")
            .flat_map(|import| import.imported_targets.iter().cloned())
            .filter(|target| target.starts_with("__tyrus_module_lucide_"))
            .collect::<HashSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        imported_targets.sort();
        for target in imported_targets {
            let Some(slug) = target
                .strip_prefix("__tyrus_module_lucide_")
                .map(|slug| slug.replace('_', "-"))
            else {
                continue;
            };
            let elements = self
                .lucide_svgs
                .get(&slug)
                .expect("Lucide assets are validated before bundle emission");
            let path_nodes = emit_svg_elements(elements);
            self.output.push_str(&format!(
                "const {target} = (props = {{}}) => {{ const {{ size, width, height, color, strokeWidth, class: className, ariaLabel, ariaHidden }} = props; const accessibility = ariaLabel ? {{ role: \"img\", \"aria-label\": ariaLabel }} : {{ \"aria-hidden\": ariaHidden ?? true }}; return h(\"svg\", {{ ...accessibility, class: className ?? \"counter-icon\", width: width ?? size ?? 18, height: height ?? size ?? 18, viewBox: \"0 0 24 24\", fill: \"none\", stroke: color ?? \"currentColor\", \"stroke-width\": strokeWidth ?? 2, \"stroke-linecap\": \"round\", \"stroke-linejoin\": \"round\" }}, {path_nodes}); }};\n"
            ));
        }
        if !self.lucide_svgs.is_empty() {
            self.output.push('\n');
        }
    }

    fn emit_match_pattern(
        &mut self,
        pattern: &MatchPattern,
        subject: &str,
        bindings: &mut Vec<String>,
    ) -> String {
        match pattern {
            MatchPattern::Wildcard => "true".to_string(),
            MatchPattern::Binding(name) => {
                bindings.push(format!("const {name} = {subject};"));
                "true".to_string()
            }
            MatchPattern::Lit(value) => {
                format!("{subject} === {}", self.emit_expr_to_string(value))
            }
            MatchPattern::ResultVariant { success, binding } => {
                if let Some(name) = binding {
                    let field = if *success { "value" } else { "error" };
                    bindings.push(format!("const {name} = {subject}.{field};"));
                }
                format!("{subject}.tag === {}", if *success { 0 } else { 1 })
            }
            MatchPattern::Tuple(elements) => {
                let mut conditions = vec![
                    format!("Array.isArray({subject})"),
                    format!("{subject}.length === {}", elements.len()),
                ];
                for (index, element) in elements.iter().enumerate() {
                    conditions.push(self.emit_match_pattern(
                        element,
                        &format!("{subject}[{index}]"),
                        bindings,
                    ));
                }
                conditions.join(" && ")
            }
            MatchPattern::Object(fields) => {
                let mut conditions = vec![format!(
                    "{subject} !== null && typeof {subject} === \"object\""
                )];
                for field in fields {
                    let key = format!("{:?}", field.key);
                    let value = format!("{subject}[{key}]");
                    conditions.push(format!(
                        "Object.prototype.hasOwnProperty.call({subject}, {key})"
                    ));
                    if let Some(literal) = &field.literal {
                        conditions
                            .push(format!("{value} === {}", self.emit_expr_to_string(literal)));
                    }
                    if let Some(binding) = &field.binding {
                        bindings.push(format!("const {binding} = {value};"));
                    }
                }
                conditions.join(" && ")
            }
            MatchPattern::Array { elements, .. } => {
                let rest_index = elements.iter().position(MatchArrayElement::is_rest);
                let required_len = elements.iter().filter(|element| !element.is_rest()).count();
                let suffix_len = rest_index.map_or(0, |index| elements.len() - index - 1);
                let mut conditions = vec![format!("Array.isArray({subject})")];
                conditions.push(if rest_index.is_some() {
                    format!("{subject}.length >= {required_len}")
                } else {
                    format!("{subject}.length === {required_len}")
                });
                for (index, element) in elements.iter().enumerate() {
                    let value = if element.is_rest() {
                        format!("{subject}.slice({index}, {subject}.length - {suffix_len})")
                    } else if rest_index.is_some_and(|rest| index > rest) {
                        let suffix_index = elements.len() - index;
                        format!("{subject}[{subject}.length - {suffix_index}]")
                    } else {
                        format!("{subject}[{index}]")
                    };
                    conditions.push(self.emit_match_pattern(&element.pattern, &value, bindings));
                }
                conditions.join(" && ")
            }
            MatchPattern::Range {
                start,
                end,
                inclusive,
            } => {
                let mut conditions = Vec::new();
                if let Some(start) = start {
                    conditions.push(format!("{subject} >= {}", self.emit_expr_to_string(start)));
                }
                if let Some(end) = end {
                    let operator = if *inclusive { "<=" } else { "<" };
                    conditions.push(format!(
                        "{subject} {operator} {}",
                        self.emit_expr_to_string(end)
                    ));
                }
                if conditions.is_empty() {
                    "false".to_string()
                } else {
                    conditions.join(" && ")
                }
            }
            MatchPattern::EnumVariant {
                enum_name,
                variant,
                binding,
            } => {
                let Some(members) = self.algebraic_enums.get(enum_name) else {
                    return format!("{subject} === {enum_name}.{variant}");
                };
                let Some((tag, member)) = members
                    .iter()
                    .enumerate()
                    .find(|(_, member)| member.name == *variant)
                else {
                    return "false".to_string();
                };
                let mut conditions = vec![format!("{subject}.tag === {tag}")];
                if let Some(binding) = binding {
                    match (&member.payload, binding.as_ref()) {
                        (EnumPayload::Tuple(payload_types), MatchPattern::Tuple(elements)) => {
                            if elements.len() != payload_types.len() {
                                return "false".to_string();
                            }
                            for (index, element) in elements.iter().enumerate() {
                                conditions.push(self.emit_match_pattern(
                                    element,
                                    &format!("{subject}.value[{index}]"),
                                    bindings,
                                ));
                            }
                        }
                        (EnumPayload::Tuple(payload_types), MatchPattern::Binding(name))
                            if payload_types.len() == 1 =>
                        {
                            bindings.push(format!("const {name} = {subject}.value[0];"));
                        }
                        (EnumPayload::Struct(_), MatchPattern::Object(_)) => {
                            conditions.push(self.emit_match_pattern(
                                binding,
                                &format!("{subject}.value"),
                                bindings,
                            ));
                        }
                        (EnumPayload::Struct(_), MatchPattern::Binding(name)) => {
                            bindings.push(format!("const {name} = {subject}.value;"));
                        }
                        (EnumPayload::Unit, _) => return "false".to_string(),
                        _ => return "false".to_string(),
                    }
                }
                conditions.join(" && ")
            }
            MatchPattern::Or(patterns) => {
                let conditions = patterns
                    .iter()
                    .map(|alternative| {
                        let mut alternative_bindings = Vec::new();
                        let condition = self.emit_match_pattern(
                            alternative,
                            subject,
                            &mut alternative_bindings,
                        );
                        if alternative_bindings.is_empty() {
                            condition
                        } else {
                            "false".to_string()
                        }
                    })
                    .collect::<Vec<_>>();
                if conditions.is_empty() {
                    "false".to_string()
                } else {
                    conditions
                        .into_iter()
                        .map(|condition| format!("({condition})"))
                        .collect::<Vec<_>>()
                        .join(" || ")
                }
            }
        }
    }

    fn emit_stmt(&mut self, stmt: &Stmt, indent: &str) {
        self.record_source_mapping(stmt.span);
        match &stmt.kind {
            StmtKind::VarDecl {
                mutable,
                name,
                value,
                onfail,
                ..
            } => {
                let kw = if *mutable { "let" } else { "const" };
                let is_computed_call = match value {
                    Some(v) => match &v.kind {
                        ExprKind::FnCall { callee, .. } => {
                            callee == "computed" || callee == "__tyrus_web_computed"
                        }
                        _ => false,
                    },
                    None => false,
                };
                let is_resource_call = match value {
                    Some(v) => match &v.kind {
                        ExprKind::FnCall { callee, .. } => {
                            callee == "resource" || callee == "__tyrus_web_resource"
                        }
                        _ => false,
                    },
                    None => false,
                };
                if value.as_ref().is_some_and(|value| matches!(
                    &value.kind,
                    ExprKind::FnCall { callee, args, .. } if args.is_empty() && is_router_view_hook(callee)
                )) {
                    self.router_views.insert(name.clone());
                } else {
                    self.router_views.remove(name);
                }
                if is_computed_call || is_resource_call {
                    self.signals.insert(name.clone());
                    if is_resource_call {
                        self.resources.insert(name.clone());
                    }
                }
                let val_str = match value {
                    Some(v) => self.emit_expr_to_string(v),
                    None => "undefined".to_string(),
                };
                if let Some(onfail) = onfail {
                    let result_name = format!("__tyrus_result_at_{}", stmt.span.start);
                    self.output.push_str(&format!(
                        "{indent}const {result_name} = {val_str};\n{indent}if ({result_name}.tag === 1) {{\n"
                    ));
                    let nested_indent = format!("{indent}  ");
                    self.output.push_str(&format!(
                        "{nested_indent}const {name} = {result_name}.error;\n"
                    ));
                    match &onfail.handler {
                        OnFailHandler::Expr(handler) => {
                            let handler = self.emit_expr_to_string(handler);
                            self.output
                                .push_str(&format!("{nested_indent}{handler};\n"));
                        }
                        OnFailHandler::Block(handler) => {
                            for statement in handler {
                                self.emit_stmt(statement, &nested_indent);
                            }
                        }
                    }
                    let handler_returns = matches!(
                        &onfail.handler,
                        OnFailHandler::Block(statements)
                            if statements
                                .last()
                                .is_some_and(|statement| matches!(statement.kind, StmtKind::Return(_)))
                    );
                    if !handler_returns {
                        self.output.push_str(&format!("{nested_indent}return;\n"));
                    }
                    self.output.push_str(&format!(
                        "{indent}}}\n{indent}{kw} {name} = {result_name}.value;\n"
                    ));
                } else {
                    self.output
                        .push_str(&format!("{indent}{kw} {name} = {val_str};\n"));
                }
            }

            StmtKind::ArrayDestructure {
                mutable,
                bindings,
                value,
            } => {
                let kw = if *mutable { "let" } else { "const" };
                let is_signal_call = match &value.kind {
                    ExprKind::FnCall { callee, .. } => {
                        callee == "signal" || callee == "__tyrus_web_signal_new"
                    }
                    _ => false,
                };
                let is_resource_call = match &value.kind {
                    ExprKind::FnCall { callee, .. } => {
                        callee == "resource" || callee == "__tyrus_web_resource"
                    }
                    _ => false,
                };
                let is_transition_call = match &value.kind {
                    ExprKind::FnCall { callee, .. } => {
                        callee == "transition" || callee == "__tyrus_web_transition"
                    }
                    _ => false,
                };

                let names: Vec<String> = bindings
                    .iter()
                    .map(|b| {
                        if b.discarded {
                            "_".to_string()
                        } else {
                            b.name.clone()
                        }
                    })
                    .collect();

                if is_signal_call && names.len() == 2 {
                    let sig_name = names[0].clone();
                    let setter_name = names[1].clone();
                    self.signals.insert(sig_name.clone());
                    self.signal_setters.push((sig_name, setter_name));
                }

                if is_resource_call && !names.is_empty() {
                    let res_name = names[0].clone();
                    self.signals.insert(res_name.clone());
                    self.resources.insert(res_name);
                }

                if is_transition_call && !names.is_empty() {
                    let pending_name = names[0].clone();
                    self.signals.insert(pending_name);
                }

                let names_str = names.join(", ");
                let val_str = self.emit_expr_to_string(value);
                self.output
                    .push_str(&format!("{indent}{kw} [{names_str}] = {val_str};\n"));
            }

            StmtKind::ObjectDestructure {
                mutable,
                bindings,
                value,
            } => {
                let kw = if *mutable { "let" } else { "const" };
                let names: Vec<String> = bindings
                    .iter()
                    .map(|b| {
                        if b.discarded {
                            "_".to_string()
                        } else {
                            b.name.clone()
                        }
                    })
                    .collect();
                let names_str = names.join(", ");
                let val_str = self.emit_expr_to_string(value);
                self.output
                    .push_str(&format!("{indent}{kw} {{ {names_str} }} = {val_str};\n"));
            }

            StmtKind::Assign { name, op, value } => {
                let maybe_setter = self
                    .signal_setters
                    .iter()
                    .find(|(s, _)| s == name)
                    .map(|(_, s)| s.clone());
                if let Some(setter) = maybe_setter {
                    let val_str = self.emit_expr_to_string(value);
                    let setter_call = match op {
                        AssignOp::Assign => format!("{setter}({val_str})"),
                        AssignOp::AddAssign => format!("{setter}({name}() + {val_str})"),
                        AssignOp::SubAssign => format!("{setter}({name}() - {val_str})"),
                        AssignOp::MulAssign => format!("{setter}({name}() * {val_str})"),
                        AssignOp::DivAssign => format!("{setter}({name}() / {val_str})"),
                        _ => format!("{setter}({val_str})"),
                    };
                    self.output.push_str(&format!("{indent}{setter_call};\n"));
                } else {
                    let op_str = match op {
                        AssignOp::Assign => "=",
                        AssignOp::AddAssign => "+=",
                        AssignOp::SubAssign => "-=",
                        AssignOp::MulAssign => "*=",
                        AssignOp::DivAssign => "/=",
                        AssignOp::ModAssign => "%=",
                        AssignOp::PowAssign => "**=",
                        AssignOp::AndAssign => "&&=",
                        AssignOp::OrAssign => "||=",
                        AssignOp::NullCoalesceAssign => "??=",
                        AssignOp::BitAndAssign => "&=",
                        AssignOp::BitOrAssign => "|=",
                        AssignOp::BitXorAssign => "^=",
                        AssignOp::ShlAssign => "<<=",
                        AssignOp::ShrAssign => ">>=",
                        AssignOp::UShrAssign => ">>>=",
                    };
                    let val_str = self.emit_expr_to_string(value);
                    self.output
                        .push_str(&format!("{indent}{name} {op_str} {val_str};\n"));
                }
            }

            StmtKind::IndexAssign { name, index, value } => {
                let idx_str = self.emit_expr_to_string(index);
                let val_str = self.emit_expr_to_string(value);
                self.output
                    .push_str(&format!("{indent}{name}[{idx_str}] = {val_str};\n"));
            }

            StmtKind::FieldAssign {
                object,
                field,
                op,
                value,
            } => {
                let obj_str = self.emit_expr_to_string(object);
                let val_str = self.emit_expr_to_string(value);
                let op_str = match op {
                    AssignOp::Assign => "=",
                    AssignOp::AddAssign => "+=",
                    AssignOp::SubAssign => "-=",
                    AssignOp::MulAssign => "*=",
                    AssignOp::DivAssign => "/=",
                    _ => "=",
                };
                self.output
                    .push_str(&format!("{indent}{obj_str}.{field} {op_str} {val_str};\n"));
            }

            StmtKind::Return(expr) => match expr {
                Some(e) => {
                    let val_str = self.emit_expr_to_string(e);
                    self.output
                        .push_str(&format!("{indent}return {val_str};\n"));
                }
                None => {
                    self.output.push_str(&format!("{indent}return;\n"));
                }
            },

            StmtKind::Expr(expr) => {
                if let ExprKind::If {
                    cond,
                    then_block,
                    else_block,
                } = &expr.kind
                {
                    let cond_str = self.emit_expr_to_string(cond);
                    self.output
                        .push_str(&format!("{indent}if ({cond_str}) {{\n"));
                    let nested_indent = format!("{indent}  ");
                    for s in then_block {
                        self.emit_stmt(s, &nested_indent);
                    }
                    if let Some(eb) = else_block {
                        self.output.push_str(&format!("{indent}}} else {{\n"));
                        for s in eb {
                            self.emit_stmt(s, &nested_indent);
                        }
                    }
                    self.output.push_str(&format!("{indent}}}\n"));
                    return;
                }
                let expr_str = self.emit_expr_to_string(expr);
                self.output.push_str(&format!("{indent}{expr_str};\n"));
            }

            StmtKind::TryCatch {
                try_body,
                catch_binding,
                catch_body,
                finally_body,
                ..
            } => {
                self.output.push_str(&format!("{indent}try {{\n"));
                let nested_indent = format!("{indent}  ");
                for statement in try_body {
                    self.emit_stmt(statement, &nested_indent);
                }
                self.output
                    .push_str(&format!("{indent}}} catch ({catch_binding}) {{\n"));
                for statement in catch_body {
                    self.emit_stmt(statement, &nested_indent);
                }
                if let Some(finally_body) = finally_body {
                    self.output.push_str(&format!("{indent}}} finally {{\n"));
                    for statement in finally_body {
                        self.emit_stmt(statement, &nested_indent);
                    }
                }
                self.output.push_str(&format!("{indent}}}\n"));
            }

            StmtKind::Match {
                expr,
                arms,
                default,
            } => {
                let temporary_id = self.temporary_id.get();
                self.temporary_id.set(temporary_id + 1);
                let subject_name = format!("__tyrus_match_{temporary_id}");
                let subject = self.emit_expr_to_string(expr);
                self.output
                    .push_str(&format!("{indent}const {subject_name} = {subject};\n"));
                let matched_name = format!("{subject_name}_matched");
                self.output
                    .push_str(&format!("{indent}let {matched_name} = false;\n"));
                for arm in arms {
                    let mut bindings = Vec::new();
                    let condition =
                        self.emit_match_pattern(&arm.pattern, &subject_name, &mut bindings);
                    self.output.push_str(&format!(
                        "{indent}if (!{matched_name} && ({condition})) {{\n"
                    ));
                    let nested_indent = format!("{indent}  ");
                    for binding in bindings {
                        self.output.push_str(&format!("{nested_indent}{binding}\n"));
                    }
                    if let Some(guard) = &arm.guard {
                        let guard_condition = self.emit_expr_to_string(guard);
                        self.output
                            .push_str(&format!("{nested_indent}if ({guard_condition}) {{\n"));
                        let body_indent = format!("{nested_indent}  ");
                        self.output
                            .push_str(&format!("{body_indent}{matched_name} = true;\n"));
                        for statement in &arm.body {
                            self.emit_stmt(statement, &body_indent);
                        }
                        self.output.push_str(&format!("{nested_indent}}}\n"));
                    } else {
                        self.output
                            .push_str(&format!("{nested_indent}{matched_name} = true;\n"));
                        for statement in &arm.body {
                            self.emit_stmt(statement, &nested_indent);
                        }
                    }
                    self.output.push_str(&format!("{indent}}}\n"));
                }
                if let Some(default_body) = default {
                    self.output
                        .push_str(&format!("{indent}if (!{matched_name}) {{\n"));
                    let nested_indent = format!("{indent}  ");
                    for statement in default_body {
                        self.emit_stmt(statement, &nested_indent);
                    }
                    self.output.push_str(&format!("{indent}}}\n"));
                }
            }

            StmtKind::While { cond, body } => {
                let cond_str = self.emit_expr_to_string(cond);
                self.output
                    .push_str(&format!("{indent}while ({cond_str}) {{\n"));
                let nested_indent = format!("{indent}  ");
                for s in body {
                    self.emit_stmt(s, &nested_indent);
                }
                self.output.push_str(&format!("{indent}}}\n"));
            }

            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => {
                let mut init_sub = self.clone_context();
                init_sub.emit_stmt(init, "");
                let init_str = init_sub.output.trim().trim_end_matches(';');
                let cond_str = self.emit_expr_to_string(cond);
                let mut update_sub = self.clone_context();
                update_sub.emit_stmt(update, "");
                let update_str = update_sub.output.trim().trim_end_matches(';');
                self.output.push_str(&format!(
                    "{indent}for ({init_str}; {cond_str}; {update_str}) {{\n"
                ));
                let nested_indent = format!("{indent}  ");
                for s in body {
                    self.emit_stmt(s, &nested_indent);
                }
                self.output.push_str(&format!("{indent}}}\n"));
            }

            StmtKind::ForOf {
                mutable,
                name,
                iterable,
                body,
            } => {
                let kw = if *mutable { "let" } else { "const" };
                let iter_str = self.emit_expr_to_string(iterable);
                self.output
                    .push_str(&format!("{indent}for ({kw} {name} of {iter_str}) {{\n"));
                let nested_indent = format!("{indent}  ");
                for s in body {
                    self.emit_stmt(s, &nested_indent);
                }
                self.output.push_str(&format!("{indent}}}\n"));
            }

            _ => {}
        }
    }

    fn emit_expr_to_string(&mut self, expr: &Expr) -> String {
        match &expr.kind {
            ExprKind::StrLit(s) => serde_json::to_string(s).unwrap_or_else(|_| format!("\"{s}\"")),
            ExprKind::IntLit(n) => n.to_string(),
            ExprKind::UIntLit(n) => n.to_string(),
            ExprKind::FloatLit(f) => f.text().to_string(),
            ExprKind::DecimalLit(d) => d.text().to_string(),
            ExprKind::BoolLit(b) => if *b { "true" } else { "false" }.to_string(),
            ExprKind::Null | ExprKind::None => "null".to_string(),

            ExprKind::Ident(name) => {
                if self.signals.contains(name) {
                    format!("{name}()")
                } else {
                    name.clone()
                }
            }

            ExprKind::PostfixIncr(inner) => {
                if let ExprKind::Ident(name) = &inner.kind {
                    if let Some(setter) = self
                        .signal_setters
                        .iter()
                        .find(|(s, _)| s == name)
                        .map(|(_, s)| s.clone())
                    {
                        return format!("{setter}({name}() + 1)");
                    }
                }
                let inner_str = self.emit_expr_to_string(inner);
                format!("{inner_str}++")
            }

            ExprKind::PostfixDecr(inner) => {
                if let ExprKind::Ident(name) = &inner.kind {
                    if let Some(setter) = self
                        .signal_setters
                        .iter()
                        .find(|(s, _)| s == name)
                        .map(|(_, s)| s.clone())
                    {
                        return format!("{setter}({name}() - 1)");
                    }
                }
                let inner_str = self.emit_expr_to_string(inner);
                format!("{inner_str}--")
            }

            ExprKind::PrefixIncr(inner) => {
                if let ExprKind::Ident(name) = &inner.kind {
                    if let Some(setter) = self
                        .signal_setters
                        .iter()
                        .find(|(s, _)| s == name)
                        .map(|(_, s)| s.clone())
                    {
                        return format!("{setter}({name}() + 1)");
                    }
                }
                let inner_str = self.emit_expr_to_string(inner);
                format!("++{inner_str}")
            }

            ExprKind::PrefixDecr(inner) => {
                if let ExprKind::Ident(name) = &inner.kind {
                    if let Some(setter) = self
                        .signal_setters
                        .iter()
                        .find(|(s, _)| s == name)
                        .map(|(_, s)| s.clone())
                    {
                        return format!("{setter}({name}() - 1)");
                    }
                }
                let inner_str = self.emit_expr_to_string(inner);
                format!("--{inner_str}")
            }

            ExprKind::BinOp { op, left, right } => {
                let left_str = self.emit_expr_to_string(left);
                let right_str = self.emit_expr_to_string(right);
                let op_str = match op {
                    BinOp::Add => "+",
                    BinOp::Sub => "-",
                    BinOp::Mul => "*",
                    BinOp::Div => "/",
                    BinOp::Mod => "%",
                    BinOp::Pow => "**",
                    BinOp::Eq => "===",
                    BinOp::Neq => "!==",
                    BinOp::Lt => "<",
                    BinOp::Lte => "<=",
                    BinOp::Gt => ">",
                    BinOp::Gte => ">=",
                    BinOp::And => "&&",
                    BinOp::Or => "||",
                    BinOp::NullCoalesce => "??",
                    BinOp::BitAnd => "&",
                    BinOp::BitOr => "|",
                    BinOp::BitXor => "^",
                    BinOp::Shl => "<<",
                    BinOp::Shr => ">>",
                    BinOp::UShr => ">>>",
                };
                format!("({left_str} {op_str} {right_str})")
            }

            ExprKind::Not(inner) => {
                let inner_str = self.emit_expr_to_string(inner);
                format!("!({inner_str})")
            }

            ExprKind::Neg(inner) => {
                let inner_str = self.emit_expr_to_string(inner);
                format!("-({inner_str})")
            }

            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let cond_str = self.emit_expr_to_string(cond);
                let then_str = self.emit_expr_to_string(then_expr);
                let else_str = self.emit_expr_to_string(else_expr);
                format!("({cond_str} ? {then_str} : {else_str})")
            }

            ExprKind::FieldAccess { object, field } => {
                if let ExprKind::Ident(enum_name) = &object.kind
                    && let Some(members) = self.algebraic_enums.get(enum_name)
                    && let Some((tag, member)) = members
                        .iter()
                        .enumerate()
                        .find(|(_, member)| member.name == *field)
                    && matches!(member.payload, EnumPayload::Unit)
                {
                    return format!("({{ tag: {tag}, variant: {field:?} }})");
                }
                if is_process_env_expr(expr) {
                    return "__TYRUS_PRIVATE_ENV_ACCESS__".to_string();
                }
                if is_process_env_expr(object) {
                    return self
                        .public_env
                        .get(field)
                        .cloned()
                        .unwrap_or_else(|| "__TYRUS_PRIVATE_ENV_ACCESS__".to_string());
                }
                if let ExprKind::Ident(name) = &object.kind {
                    if self.resources.contains(name)
                        && (field == "loading"
                            || field == "error"
                            || field == "status"
                            || field == "cancel"
                            || field == "mutate"
                            || field == "refetch")
                    {
                        return format!("{name}.{field}");
                    }
                }
                let obj_str = self.emit_expr_to_string(object);
                format!("{obj_str}.{field}")
            }

            ExprKind::OptionalFieldAccess { object, field } => {
                if let ExprKind::Ident(name) = &object.kind {
                    if self.resources.contains(name)
                        && (field == "loading"
                            || field == "error"
                            || field == "status"
                            || field == "cancel"
                            || field == "mutate"
                            || field == "refetch")
                    {
                        return format!("{name}?.{field}");
                    }
                }
                let obj_str = self.emit_expr_to_string(object);
                format!("{obj_str}?.{field}")
            }

            ExprKind::IndexAccess { object, index } => {
                let obj_str = self.emit_expr_to_string(object);
                let idx_str = self.emit_expr_to_string(index);
                format!("{obj_str}[{idx_str}]")
            }

            ExprKind::FnCall { callee, args, .. } => {
                let args_str: Vec<String> = args
                    .iter()
                    .map(|a| {
                        if let ExprKind::PostfixIncr(inner) | ExprKind::PrefixIncr(inner) = &a.kind
                        {
                            if let ExprKind::Ident(name) = &inner.kind {
                                if self
                                    .signal_setters
                                    .iter()
                                    .any(|(s, setter)| s == name && setter == callee)
                                {
                                    return format!("{name}() + 1");
                                }
                            }
                        }
                        if let ExprKind::PostfixDecr(inner) | ExprKind::PrefixDecr(inner) = &a.kind
                        {
                            if let ExprKind::Ident(name) = &inner.kind {
                                if self
                                    .signal_setters
                                    .iter()
                                    .any(|(s, setter)| s == name && setter == callee)
                                {
                                    return format!("{name}() - 1");
                                }
                            }
                        }
                        self.emit_expr_to_string(a)
                    })
                    .collect();
                format!("{callee}({})", args_str.join(", "))
            }

            ExprKind::CallValue { callee, args, .. } => {
                let callee_str = self.emit_expr_to_string(callee);
                let args_str: Vec<String> = args
                    .iter()
                    .map(|a| {
                        if let ExprKind::PostfixIncr(inner) | ExprKind::PrefixIncr(inner) = &a.kind
                        {
                            if let ExprKind::Ident(name) = &inner.kind {
                                if self
                                    .signal_setters
                                    .iter()
                                    .any(|(s, setter)| s == name && setter == &callee_str)
                                {
                                    return format!("{name}() + 1");
                                }
                            }
                        }
                        if let ExprKind::PostfixDecr(inner) | ExprKind::PrefixDecr(inner) = &a.kind
                        {
                            if let ExprKind::Ident(name) = &inner.kind {
                                if self
                                    .signal_setters
                                    .iter()
                                    .any(|(s, setter)| s == name && setter == &callee_str)
                                {
                                    return format!("{name}() - 1");
                                }
                            }
                        }
                        self.emit_expr_to_string(a)
                    })
                    .collect();
                format!("{callee_str}({})", args_str.join(", "))
            }

            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            } => {
                if let ExprKind::Ident(enum_name) = &object.kind
                    && let Some(members) = self.algebraic_enums.get(enum_name)
                    && let Some((tag, member)) = members
                        .iter()
                        .enumerate()
                        .find(|(_, member)| member.name == *method)
                {
                    let payload = match member.payload {
                        EnumPayload::Unit => return format!("{enum_name}.{method}"),
                        EnumPayload::Tuple(_) => format!(
                            "[{}]",
                            args.iter()
                                .map(|arg| self.emit_expr_to_string(arg))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                        EnumPayload::Struct(_) => args
                            .first()
                            .map_or_else(|| "{}".to_string(), |arg| self.emit_expr_to_string(arg)),
                    };
                    return format!("({{ tag: {tag}, variant: {method:?}, value: {payload} }})");
                }
                let obj_str = self.emit_expr_to_string(object);
                if method == "copy" && args.is_empty() {
                    return obj_str;
                }
                let args_str: Vec<String> =
                    args.iter().map(|a| self.emit_expr_to_string(a)).collect();
                format!("{obj_str}.{method}({})", args_str.join(", "))
            }

            ExprKind::OptionalMethodCall {
                object,
                method,
                args,
                ..
            } => {
                let obj_str = self.emit_expr_to_string(object);
                let args_str: Vec<String> =
                    args.iter().map(|a| self.emit_expr_to_string(a)).collect();
                format!("{obj_str}?.{method}({})", args_str.join(", "))
            }

            ExprKind::ArrowFn {
                is_async,
                params,
                body,
                ..
            } => {
                let async_prefix = if *is_async { "async " } else { "" };
                let param_names: Vec<String> = params
                    .iter()
                    .map(|p| match &p.pattern {
                        ParamPattern::Name(b) => b.clone(),
                        ParamPattern::Array(names) => format!("[{}]", names.join(", ")),
                        ParamPattern::Object(names) => format!("{{ {} }}", names.join(", ")),
                    })
                    .collect();
                let params_str = param_names.join(", ");

                if body.len() == 1 {
                    if let StmtKind::Expr(e) = &body[0].kind {
                        let is_multistmt_if = match &e.kind {
                            ExprKind::If { then_block, .. } => {
                                then_block.len() > 1
                                    || then_block.iter().any(|s| {
                                        !matches!(
                                            &s.kind,
                                            StmtKind::Return(Some(_)) | StmtKind::Expr(_)
                                        )
                                    })
                            }
                            _ => false,
                        };
                        if !is_multistmt_if {
                            let e_str = self.emit_expr_to_string(e);
                            let e_str = if matches!(
                                &e.kind,
                                ExprKind::ObjectLit(_) | ExprKind::ObjectUpdate { .. }
                            ) {
                                format!("({e_str})")
                            } else {
                                e_str
                            };
                            return format!("{async_prefix}({params_str}) => {e_str}");
                        }
                    }
                    if let StmtKind::Return(Some(e)) = &body[0].kind {
                        let e_str = self.emit_expr_to_string(e);
                        let e_str = if matches!(
                            &e.kind,
                            ExprKind::ObjectLit(_) | ExprKind::ObjectUpdate { .. }
                        ) {
                            format!("({e_str})")
                        } else {
                            e_str
                        };
                        return format!("{async_prefix}({params_str}) => {e_str}");
                    }
                }

                let mut body_str = String::new();
                for s in body {
                    let mut sub = self.clone_context();
                    sub.emit_stmt(s, "  ");
                    body_str.push_str(&sub.output);
                }
                format!("{async_prefix}({params_str}) => {{\n{body_str}}}")
            }

            ExprKind::ObjectLit(fields) => {
                let field_strs: Vec<String> = fields
                    .iter()
                    .map(|(k, v)| {
                        let v_str = self.emit_expr_to_string(v);
                        format!("{k}: {v_str}")
                    })
                    .collect();
                format!("{{ {} }}", field_strs.join(", "))
            }

            ExprKind::ArrayLit(elements) => {
                let elem_strs: Vec<String> = elements
                    .iter()
                    .map(|e| self.emit_expr_to_string(e))
                    .collect();
                format!("[{}]", elem_strs.join(", "))
            }

            ExprKind::JsxElement(elem) => self.emit_jsx_element(elem),
            ExprKind::JsxFragment(frag) => self.emit_jsx_fragment(frag),

            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                let cond_str = self.emit_expr_to_string(cond);
                let then_val = then_block
                    .last()
                    .and_then(|s| match &s.kind {
                        StmtKind::Return(Some(e)) | StmtKind::Expr(e) => {
                            Some(self.emit_expr_to_string(e))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| "null".to_string());
                let else_val = else_block
                    .as_ref()
                    .and_then(|b| b.last())
                    .and_then(|s| match &s.kind {
                        StmtKind::Return(Some(e)) | StmtKind::Expr(e) => {
                            Some(self.emit_expr_to_string(e))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| "null".to_string());
                format!("({cond_str} ? {then_val} : {else_val})")
            }

            ExprKind::Await(inner) => {
                let inner_str = self.emit_expr_to_string(inner);
                format!("(await {inner_str})")
            }

            ExprKind::TypeAssert { value, .. } | ExprKind::ConstAssert(value) => {
                self.emit_expr_to_string(value)
            }

            ExprKind::Try(inner) | ExprKind::Unwrap(inner) => self.emit_expr_to_string(inner),

            ExprKind::TemplateLit(parts) => {
                let mut out = String::from("`");
                for part in parts {
                    match part {
                        TemplatePart::Text(t) => {
                            let escaped = t
                                .replace('\\', "\\\\")
                                .replace('`', "\\`")
                                .replace("${", "\\${");
                            out.push_str(&escaped);
                        }
                        TemplatePart::Expr(e, _) => {
                            let e_str = self.emit_expr_to_string(e);
                            out.push_str(&format!("${{{e_str}}}"));
                        }
                    }
                }
                out.push('`');
                out
            }

            ExprKind::Borrow { place, name, .. } => {
                if let Some(place_expr) = place {
                    self.emit_expr_to_string(place_expr)
                } else if self.signals.contains(name) {
                    format!("{name}()")
                } else {
                    name.clone()
                }
            }

            _ => "null".to_string(),
        }
    }

    fn emit_jsx_element(&mut self, elem: &JsxElement) -> String {
        let is_native_html = !elem.tag.starts_with(|c: char| c.is_ascii_uppercase())
            && !elem.tag.contains(|c: char| c.is_ascii_uppercase())
            && !elem.tag.starts_with("__tyrus_module_");

        let tag = if !is_native_html {
            elem.tag.clone()
        } else {
            format!("\"{}\"", elem.tag)
        };

        let mut props_strs = Vec::new();
        if let Some(comp) = &self.current_component {
            props_strs.push(format!("\"data-tyr\": \"{comp}\""));
        }
        for attr in &elem.attributes {
            let is_event = attr.name.starts_with("on");
            let is_bind = attr.name.starts_with("bind:");
            let key = if attr.name.contains(':') || attr.name.contains('-') || attr.name == "class"
            {
                format!("\"{}\"", attr.name)
            } else {
                attr.name.clone()
            };
            match &attr.value {
                Some(JsxAttributeValue::Str(s)) => {
                    let s_val = serde_json::to_string(s).unwrap_or_else(|_| format!("\"{s}\""));
                    props_strs.push(format!("{key}: {s_val}"));
                }
                Some(JsxAttributeValue::Expr(e)) => {
                    let e_str = self.emit_expr_to_string(e);
                    if is_event
                        || is_bind
                        || attr.name == "ref"
                        || matches!(e.kind, ExprKind::ArrowFn { .. })
                    {
                        props_strs.push(format!("{key}: {e_str}"));
                    } else if is_native_html {
                        props_strs.push(format!("{key}: () => ({e_str})"));
                    } else {
                        props_strs.push(format!("get {key}() {{ return {e_str}; }}"));
                    }
                }
                None => {
                    props_strs.push(format!("{key}: true"));
                }
            }
        }

        let props_arg = if props_strs.is_empty() {
            "null".to_string()
        } else {
            format!("{{ {} }}", props_strs.join(", "))
        };

        let mut children_args = Vec::new();
        for child in &elem.children {
            match child {
                JsxChild::Element(child_elem) => {
                    children_args.push(self.emit_jsx_element(child_elem));
                }
                JsxChild::Fragment(child_frag) => {
                    children_args.push(self.emit_jsx_fragment(child_frag));
                }
                JsxChild::Text(text) => {
                    let formatted = if text.ends_with(':') {
                        format!("{text} ")
                    } else {
                        text.clone()
                    };
                    children_args.push(
                        serde_json::to_string(&formatted)
                            .unwrap_or_else(|_| format!("\"{formatted}\"")),
                    );
                }
                JsxChild::Expr(expr) => {
                    if self.expr_reads_any_signal(expr)
                        && !matches!(expr.kind, ExprKind::ArrowFn { .. })
                    {
                        let inner = self.emit_expr_to_string(expr);
                        children_args.push(format!("() => ({inner})"));
                        continue;
                    }
                    children_args.push(self.emit_expr_to_string(expr));
                }
            }
        }

        if children_args.is_empty() {
            format!("h({tag}, {props_arg})")
        } else {
            format!("h({tag}, {props_arg}, {})", children_args.join(", "))
        }
    }

    fn emit_jsx_fragment(&mut self, frag: &JsxFragment) -> String {
        let mut children_args = Vec::new();
        for child in &frag.children {
            match child {
                JsxChild::Element(child_elem) => {
                    children_args.push(self.emit_jsx_element(child_elem));
                }
                JsxChild::Fragment(child_frag) => {
                    children_args.push(self.emit_jsx_fragment(child_frag));
                }
                JsxChild::Text(text) => {
                    let formatted = if text.ends_with(':') {
                        format!("{text} ")
                    } else {
                        text.clone()
                    };
                    children_args.push(
                        serde_json::to_string(&formatted)
                            .unwrap_or_else(|_| format!("\"{formatted}\"")),
                    );
                }
                JsxChild::Expr(expr) => {
                    if self.expr_reads_any_signal(expr)
                        && !matches!(expr.kind, ExprKind::ArrowFn { .. })
                    {
                        let inner = self.emit_expr_to_string(expr);
                        children_args.push(format!("() => ({inner})"));
                        continue;
                    }
                    children_args.push(self.emit_expr_to_string(expr));
                }
            }
        }
        format!("h(\"\", null, {})", children_args.join(", "))
    }

    /// Decides whether a JSX expression child must become a reactive slot. Every subexpression is
    /// inspected; only arrow functions and nested JSX stop the search, because they are emitted with
    /// their own reactivity.
    fn expr_reads_any_signal(&self, expr: &Expr) -> bool {
        let reads = |value: &Expr| self.expr_reads_any_signal(value);
        match &expr.kind {
            ExprKind::Ident(name) => {
                self.signals.contains(name) || self.router_views.contains(name)
            }
            ExprKind::Borrow { name, place, .. } => {
                self.signals.contains(name) || place.as_deref().is_some_and(reads)
            }
            ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
                reads(object)
            }
            ExprKind::IndexAccess { object, index } => reads(object) || reads(index),
            ExprKind::BinOp { left, right, .. }
            | ExprKind::Pipeline { left, right }
            | ExprKind::In {
                key: left,
                object: right,
            }
            | ExprKind::Range {
                start: left,
                end: right,
                ..
            }
            | ExprKind::ArrayRepeat {
                value: left,
                count: right,
            } => reads(left) || reads(right),
            ExprKind::ChainedComparison { terms, .. } => terms.iter().any(reads),
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => reads(cond) || reads(then_expr) || reads(else_expr),
            ExprKind::FnCall { callee, args, .. } => {
                self.signals.contains(callee)
                    || is_router_view_hook(callee)
                    || args.iter().any(reads)
            }
            ExprKind::CallValue { callee, args, .. } => reads(callee) || args.iter().any(reads),
            ExprKind::MethodCall { object, args, .. }
            | ExprKind::OptionalMethodCall { object, args, .. } => {
                reads(object) || args.iter().any(reads)
            }
            ExprKind::TemplateLit(parts) => parts.iter().any(|part| match part {
                TemplatePart::Text(_) => false,
                TemplatePart::Expr(value, _) => reads(value),
            }),
            ExprKind::ObjectLit(fields) => fields.iter().any(|(_, value)| reads(value)),
            ExprKind::ObjectUpdate { base, fields } => {
                reads(base) || fields.iter().any(|(_, value)| reads(value))
            }
            ExprKind::ArrayLit(values) => values.iter().any(reads),
            ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
                initial.as_deref().is_some_and(reads)
            }
            ExprKind::Not(inner)
            | ExprKind::Neg(inner)
            | ExprKind::BitNot(inner)
            | ExprKind::PrefixIncr(inner)
            | ExprKind::PrefixDecr(inner)
            | ExprKind::PostfixIncr(inner)
            | ExprKind::PostfixDecr(inner)
            | ExprKind::Unwrap(inner)
            | ExprKind::Typeof(inner)
            | ExprKind::Await(inner)
            | ExprKind::Try(inner)
            | ExprKind::Spread(inner)
            | ExprKind::ConstAssert(inner)
            | ExprKind::Comptime(inner)
            | ExprKind::TypeAssert { value: inner, .. }
            | ExprKind::Is { expr: inner, .. } => reads(inner),
            ExprKind::StrLit(_)
            | ExprKind::RegexLit { .. }
            | ExprKind::IntLit(_)
            | ExprKind::UIntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::DecimalLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Null
            | ExprKind::None
            | ExprKind::Topic
            | ExprKind::ArrowFn { .. }
            | ExprKind::If { .. }
            | ExprKind::Loop { .. }
            | ExprKind::JsxElement(_)
            | ExprKind::JsxFragment(_) => false,
        }
    }
}

#[cfg(test)]
#[path = "web/tests.rs"]
mod reactive_runtime_tests;
