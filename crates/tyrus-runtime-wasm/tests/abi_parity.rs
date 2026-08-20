//! The two runtimes export one C ABI, and this test is what enforces it.
//!
//! Generated code declares a runtime function once and calls it on either
//! target. When the two crates disagree about a signature, `wasm-ld` does not
//! reject the program: it emits a *warning* and links a stub that traps if the
//! call is ever reached. Nothing failed at build time, so the divergence
//! surfaced as an "unreachable" in the browser, far from its cause. That is how
//! 122 of the 233 shared symbols came to disagree — a second hand-written copy
//! of a module drifts silently, and review does not catch it.
//!
//! The durable fix is that the runtime is one source: pure computation lives in
//! `tyrus-runtime` and is pulled into this crate with `#[path]`. This test is
//! the guard on that arrangement. It fails when
//!
//!   * a symbol both crates define disagrees on parameter or return types,
//!   * a symbol is defined twice in this crate (a copy reintroduced next to the
//!     shared original — a link error, but only after a full wasm build),
//!   * or [`KNOWN_DIVERGENCES`] names a symbol that no longer diverges.
//!
//! The last one matters most: the allowlist can only shrink. Every entry is a
//! stub whose signature was invented rather than ported, and each is a program
//! that traps instead of failing gracefully. Removing an entry — by giving the
//! stub the native signature — is progress the test then locks in.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Stubs whose signature still disagrees with the native runtime.
///
/// These are the subsystems a browser sandbox genuinely cannot provide (OS,
/// filesystem, network, HTTP server, async executor, wall-clock temporal). Being
/// unavailable is fine; a stub with the *wrong* signature is not, because
/// generated code that calls it traps rather than reaching the stub's graceful
/// default. Give the stub the native signature and delete its line here.
const KNOWN_DIVERGENCES: &[&str] = &[
    "tyrus_async_block_on",
    "tyrus_async_task_free",
    "tyrus_async_task_new",
    "tyrus_async_task_retain",
    "tyrus_async_task_schedule",
    "tyrus_console_stderr_color_enabled",
    "tyrus_crypto_encode_utf8",
    "tyrus_crypto_rand_random_bytes",
    "tyrus_crypto_rand_random_int",
    "tyrus_crypto_timing_safe_equal",
    "tyrus_drop_async_aggregate_error",
    "tyrus_env_get_bool",
    "tyrus_env_get_f64",
    "tyrus_env_get_i64",
    "tyrus_env_get_u64",
    "tyrus_env_require",
    "tyrus_figlet",
    "tyrus_fs_take_error",
    "tyrus_http_own_response_body",
    "tyrus_http_reply_clear_cookie",
    "tyrus_http_reply_error",
    "tyrus_http_reply_set_cookie",
    "tyrus_http_router_all",
    "tyrus_http_router_cors",
    "tyrus_http_router_fallback",
    "tyrus_http_router_free",
    "tyrus_http_router_listen",
    "tyrus_http_router_new",
    "tyrus_http_set_validation_error",
    "tyrus_net_ping",
    "tyrus_net_resolve",
    "tyrus_net_reverse_lookup",
    "tyrus_net_supports_icmp",
    "tyrus_net_traceroute",
    "tyrus_os_accessible_color_contrast",
    "tyrus_os_allow_sleep",
    "tyrus_os_arch",
    "tyrus_os_clipboard_write",
    "tyrus_os_cpu_temp",
    "tyrus_os_cpus",
    "tyrus_os_has_capability",
    "tyrus_os_is_dark_mode",
    "tyrus_os_is_screen_locked",
    "tyrus_os_is_session_locked",
    "tyrus_os_load_avg",
    "tyrus_os_network_interfaces",
    "tyrus_os_notify",
    "tyrus_os_open_url",
    "tyrus_os_platform",
    "tyrus_os_prevent_sleep",
    "tyrus_os_request_attention",
    "tyrus_os_reveal_in_folder",
    "tyrus_os_system_fonts",
    "tyrus_os_take_error",
    "tyrus_os_trash",
    "tyrus_os_user_info",
    "tyrus_process_argv",
    "tyrus_process_cpu_usage",
    "tyrus_process_memory_usage",
    "tyrus_process_pid",
    "tyrus_process_ppid",
    "tyrus_process_uptime",
    "tyrus_promise_aggregate_error_at",
    "tyrus_promise_aggregate_error_count",
    "tyrus_promise_clone_aggregate_error",
    "tyrus_promise_error_code",
    "tyrus_promise_error_message",
    "tyrus_promise_free",
    "tyrus_promise_fulfill",
    "tyrus_promise_fulfill_owned",
    "tyrus_promise_pending",
    "tyrus_promise_propagate_failure",
    "tyrus_promise_reject",
    "tyrus_promise_reject_pending",
    "tyrus_promise_resolve",
    "tyrus_promise_resolve_void",
    "tyrus_promise_retain",
    "tyrus_promise_state",
    "tyrus_promise_take_value",
    "tyrus_promise_value_ptr",
    "tyrus_stdout_is_terminal",
    "tyrus_style",
    "tyrus_tasks_cancel",
    "tyrus_tasks_sleep",
    "tyrus_temporal_instant_add_duration",
    "tyrus_temporal_instant_from",
    "tyrus_temporal_instant_from_epoch_milliseconds",
    "tyrus_temporal_instant_now",
    "tyrus_temporal_instant_subtract_duration",
    "tyrus_temporal_instant_to_epoch_milliseconds",
    "tyrus_temporal_instant_to_string",
    "tyrus_temporal_instant_to_zoned_date_time",
    "tyrus_temporal_take_error",
];

/// One exported function, reduced to what the ABI actually cares about.
#[derive(Debug, PartialEq, Eq)]
struct Signature {
    file: String,
    parameters: Vec<String>,
    result: String,
}

impl Signature {
    fn render(&self) -> String {
        format!("({}) -> {}", self.parameters.join(", "), self.result)
    }
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the crate sits two levels below the workspace root")
        .to_path_buf()
}

/// Strip the module path off a type so `crate::abi::TyrusArray` and
/// `TyrusArray` compare equal — the same type reached by two paths.
fn normalize(kind: &str) -> String {
    let collapsed = kind.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::with_capacity(collapsed.len());
    let mut token = String::new();
    for character in collapsed.chars() {
        if character.is_alphanumeric() || character == '_' || character == ':' {
            token.push(character);
        } else {
            out.push_str(token.rsplit("::").next().unwrap_or(&token));
            token.clear();
            out.push(character);
        }
    }
    out.push_str(token.rsplit("::").next().unwrap_or(&token));
    out
}

/// Split a parameter list on the commas that separate parameters, ignoring the
/// ones nested inside `Option<...>` or a function type.
fn split_parameters(list: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();
    for character in list.chars() {
        match character {
            '<' | '(' | '[' => depth += 1,
            '>' | ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(character);
    }
    if !current.trim().is_empty() {
        parts.push(current);
    }
    parts
        .iter()
        .map(|part| normalize(part.split_once(':').map_or(part.as_str(), |(_, kind)| kind)))
        .collect()
}

/// Collect every `extern "C"` export declared in `source`.
///
/// Bodies are found by brace balance rather than by regex, so a `{` inside the
/// function does not end it early.
fn exports_in(source: &str, file: &str, into: &mut BTreeMap<String, Vec<Signature>>) {
    let bytes = source.as_bytes();
    let mut cursor = 0usize;
    while let Some(offset) = source[cursor..].find("extern \"C\" fn ") {
        let start = cursor + offset;
        cursor = start + "extern \"C\" fn ".len();
        // Only exported functions form the ABI; `extern "C" { fn .. }` blocks
        // and private helpers do not.
        let prefix = &source[start.saturating_sub(24)..start];
        if !prefix.contains("pub ") {
            continue;
        }
        let name_end = source[cursor..]
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .map_or(source.len(), |end| cursor + end);
        let name = source[cursor..name_end].to_string();
        // A `macro_rules!` template writes `extern "C" fn $name(..)`. The
        // expansions are shared source on both sides, so the template itself
        // carries no parity information.
        if name.is_empty() {
            continue;
        }
        let Some(open) = source[name_end..].find('(') else {
            continue;
        };
        let open = name_end + open;
        let mut depth = 0i32;
        let mut close = open;
        for (index, byte) in bytes[open..].iter().enumerate() {
            match byte {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = open + index;
                        break;
                    }
                }
                _ => {}
            }
        }
        let parameters = split_parameters(&source[open + 1..close]);
        let tail = &source[close + 1..];
        let body = tail.find('{').unwrap_or(tail.len());
        let result = tail[..body]
            .trim()
            .strip_prefix("->")
            .map_or_else(|| "()".to_string(), |kind| normalize(kind.trim()));
        into.entry(name).or_default().push(Signature {
            file: file.to_string(),
            parameters,
            result,
        });
        cursor = close;
    }
}

fn exports_of(files: &[PathBuf]) -> BTreeMap<String, Vec<Signature>> {
    let mut map = BTreeMap::new();
    for path in files {
        let source = fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        exports_in(&source, name, &mut map);
    }
    map
}

fn rust_sources(directory: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("cannot list {}: {error}", directory.display()))
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .collect();
    files.sort();
    files
}

/// The native modules this crate pulls in, read out of its own `lib.rs` so the
/// test cannot fall behind the list it checks.
fn shared_modules(root: &Path) -> Vec<PathBuf> {
    let lib = fs::read_to_string(root.join("crates/tyrus-runtime-wasm/src/lib.rs"))
        .expect("the wasm crate has a lib.rs");
    let mut paths = Vec::new();
    for line in lib.lines() {
        let Some(rest) = line.trim().strip_prefix("#[path = \"") else {
            continue;
        };
        let Some(relative) = rest.split('"').next() else {
            continue;
        };
        paths.push(
            root.join("crates/tyrus-runtime-wasm/src")
                .join(relative)
                .canonicalize()
                .unwrap_or_else(|error| panic!("shared module {relative} is missing: {error}")),
        );
    }
    assert!(
        !paths.is_empty(),
        "no `#[path]` modules found — either the wasm crate stopped sharing native source, or this \
         test can no longer find them; both are worth failing on"
    );
    paths
}

fn wasm_exports(root: &Path) -> BTreeMap<String, Vec<Signature>> {
    let mut files = rust_sources(&root.join("crates/tyrus-runtime-wasm/src"));
    files.extend(shared_modules(root));
    exports_of(&files)
}

#[test]
fn shared_symbols_agree_on_their_signature() {
    let root = workspace_root();
    let native = exports_of(&rust_sources(&root.join("crates/tyrus-runtime/src")));
    let wasm = wasm_exports(&root);
    let allowed: BTreeSet<&str> = KNOWN_DIVERGENCES.iter().copied().collect();

    let mut problems = Vec::new();
    for (name, native_signatures) in &native {
        let Some(wasm_signatures) = wasm.get(name) else {
            continue;
        };
        if allowed.contains(name.as_str()) {
            continue;
        }
        let native_signature = &native_signatures[0];
        if wasm_signatures.iter().any(|candidate| {
            candidate.parameters != native_signature.parameters
                || candidate.result != native_signature.result
        }) {
            problems.push(format!(
                "  {name}\n    tyrus-runtime      [{}] {}\n    tyrus-runtime-wasm [{}] {}",
                native_signature.file,
                native_signature.render(),
                wasm_signatures[0].file,
                wasm_signatures[0].render(),
            ));
        }
    }

    assert!(
        problems.is_empty(),
        "{} runtime symbol(s) disagree across targets. Generated code declares each of these once \
         and calls it on both, so a mismatch links a trapping stub instead of the function. Share \
         the native module with `#[path]` rather than writing a second copy:\n{}",
        problems.len(),
        problems.join("\n")
    );
}

#[test]
fn no_symbol_is_defined_twice_in_the_wasm_runtime() {
    let wasm = wasm_exports(&workspace_root());
    let duplicates: Vec<String> = wasm
        .iter()
        .filter_map(|(name, signatures)| {
            let files: BTreeSet<&str> = signatures
                .iter()
                .map(|signature| signature.file.as_str())
                .collect();
            // Two definitions in one file are the `#[cfg]` split of a
            // target-divergent helper; two files are a copy that shadows the
            // shared original.
            (files.len() > 1).then(|| {
                format!(
                    "  {name} is defined in {}",
                    files.into_iter().collect::<Vec<_>>().join(" and ")
                )
            })
        })
        .collect();

    assert!(
        duplicates.is_empty(),
        "{} symbol(s) have two definitions in the wasm runtime, which is a duplicate-symbol link \
         error that only shows up in a full wasm build:\n{}",
        duplicates.len(),
        duplicates.join("\n")
    );
}

#[test]
fn the_divergence_allowlist_has_no_stale_entries() {
    let root = workspace_root();
    let native = exports_of(&rust_sources(&root.join("crates/tyrus-runtime/src")));
    let wasm = wasm_exports(&root);

    let stale: Vec<&str> = KNOWN_DIVERGENCES
        .iter()
        .copied()
        .filter(|name| match (native.get(*name), wasm.get(*name)) {
            (Some(native_signatures), Some(wasm_signatures)) => {
                native_signatures[0].parameters == wasm_signatures[0].parameters
                    && native_signatures[0].result == wasm_signatures[0].result
            }
            // A symbol one side stopped exporting cannot diverge either.
            _ => true,
        })
        .collect();

    assert!(
        stale.is_empty(),
        "{} allowlist entr(y/ies) no longer diverge. Delete them from KNOWN_DIVERGENCES so the \
         parity that was won stays won:\n  {}",
        stale.len(),
        stale.join("\n  ")
    );

    let mut sorted = KNOWN_DIVERGENCES.to_vec();
    sorted.sort_unstable();
    assert_eq!(
        KNOWN_DIVERGENCES,
        sorted.as_slice(),
        "keep KNOWN_DIVERGENCES sorted so entries are easy to find and remove"
    );
}
