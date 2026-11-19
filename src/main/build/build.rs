use super::{codegen, compile, sealed_env};
use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use tyrus_core::{env as tyrus_env, module_loader, project};

mod source_map;
#[path = "web.rs"]
mod web;

pub(super) fn parse_pgo_mode(args: &[String], release: bool) -> compile::PgoMode {
    match pgo_mode_from(args, release) {
        Ok(mode) => mode,
        Err(message) => {
            eprintln!("{message}");
            process::exit(1);
        }
    }
}

pub(super) fn pgo_mode_from(args: &[String], release: bool) -> Result<compile::PgoMode, String> {
    let generate = args.iter().any(|arg| arg == "--pgo-generate");
    let use_profile = args.iter().any(|arg| arg == "--pgo-use");
    if generate && use_profile {
        return Err("error: `--pgo-generate` and `--pgo-use` are the two halves of the same workflow; pass one at a time".to_string());
    }
    if (generate || use_profile) && !release {
        return Err("error: profile-guided optimization needs `--release`\nnote: an instrumented `-O0` build profiles code the optimizer never sees".to_string());
    }
    Ok(match (generate, use_profile) {
        (true, _) => compile::PgoMode::Generate,
        (_, true) => compile::PgoMode::Use,
        _ => compile::PgoMode::Off,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn cmd_build(
    dir: &Path,
    release: bool,
    rotate_seal_key: bool,
    test_mode: bool,
    entry_path: Option<&Path>,
    compile_target: codegen::CompileTarget,
    sandbox: bool,
    pgo: compile::PgoMode,
    dev_web_inspector: bool,
) -> PathBuf {
    let config = project::load_project(dir).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    let tailwind_cli =
        if config.tailwind_enabled() && matches!(compile_target, codegen::CompileTarget::Native) {
            Some(crate::tailwind::ensure_cli().unwrap_or_else(|error| {
                eprintln!("error: {error}");
                process::exit(1);
            }))
        } else {
            None
        };

    let project_name = &config.project.name;
    let entry = entry_path.map_or_else(|| dir.join("src/main.tyr"), |path| dir.join(path));

    if !entry.exists() {
        eprintln!("error: entry file `{}` not found", entry.display());
        process::exit(1);
    }

    let optimized = release || config.build.optimize;
    let profile = if optimized { "release" } else { "debug" };
    eprintln!(
        "  Compiling {} v{} ({profile})",
        project_name, config.project.version
    );

    let env_schema = if sandbox {
        None
    } else {
        let raw = tyrus_env::load_env_schema(dir, &config).unwrap_or_else(|e| {
            eprintln!("error: {e}");
            process::exit(1);
        });
        match raw {
            Some((schema, diagnostics)) => {
                if let Err(e) = tyrus_env::sync_env_example(&schema) {
                    eprintln!(
                        "warning: could not write `{}`: {e}",
                        tyrus_env::example_path(&schema.file_path).display()
                    );
                }
                if !diagnostics.is_empty() {
                    let rendered = diagnostics
                        .iter()
                        .map(|diagnostic| {
                            tyrus_env::render_env_diagnostic(
                                &schema.file_path,
                                &schema.source,
                                &schema.vars,
                                diagnostic,
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    eprintln!("{rendered}");
                    process::exit(1);
                }
                Some(schema)
            }
            None => None,
        }
    };

    let env_sealed = config
        .security
        .as_ref()
        .is_some_and(|security| security.env_sealed);

    let worker_threads = config.runtime.worker_threads;
    if worker_threads == Some(0) {
        eprintln!("error: `runtime.workerThreads` must be at least 1");
        process::exit(1);
    }
    if rotate_seal_key && !env_sealed {
        eprintln!("error: `--rotate-seal-key` requires `security.envSealed` to be true");
        process::exit(1);
    }

    let restriction = if sandbox {
        module_loader::ModuleRestriction::Sandbox
    } else if matches!(compile_target, codegen::CompileTarget::Wasm) {
        module_loader::ModuleRestriction::WasmTarget
    } else {
        module_loader::ModuleRestriction::None
    };
    let program = module_loader::load_program_sandboxed(&entry, env_schema.as_ref(), restriction)
        .unwrap_or_else(|e| {
            eprintln!("{e}");
            process::exit(1);
        });

    let uses_test_framework = tyrus_core::test::program_uses_test_framework(&program);
    if !test_mode && uses_test_framework {
        eprintln!(
            "error: `{}` uses `tyrus:test`, which only `tyrus test` can run\nhelp: move the tests into a `*.test.tyr` file, for example under `__tests__/`, and run `tyrus test`",
            entry.display()
        );
        process::exit(1);
    }

    let target_dir = dir.join("target");
    fs::create_dir_all(&target_dir).unwrap();
    let sealed_env = if env_sealed {
        let Some(schema) = env_schema.as_ref() else {
            eprintln!("error: `security.envSealed` requires `security.envFile` to be configured");
            process::exit(1);
        };
        let seal_artifact_dir = target_dir.join(profile);
        fs::create_dir_all(&seal_artifact_dir).unwrap();
        let sealed = sealed_env::prepare(
            project_name,
            &schema.source,
            &seal_artifact_dir,
            rotate_seal_key,
        )
        .unwrap_or_else(|e| {
            eprintln!("error: {e}");
            process::exit(1);
        });
        eprintln!("  Sealed env → {}", sealed.sealed_path.display());
        if sealed.generated_key {
            eprintln!("  Generated seal key → {}", sealed.key_path.display());
        } else {
            eprintln!("  Reusing seal key → {}", sealed.key_path.display());
        }
        eprintln!("  Public seal key → {}", sealed.public_key_path.display());
        Some(codegen::SealedEnvMetadata {
            project_name: project_name.clone(),
            fingerprint: sealed.fingerprint,
        })
    } else {
        None
    };

    // A test binary never overwrites the program's own binary: `tyrus build`
    // writes `target/<profile>/<project>`, while a test file compiles below
    // `target/test/files/<file stem>`. Sharing the path meant a `tyrus test` run
    // silently replaced the artifact that profiling and leak checks measure.
    let (artifact_dir, artifact_stem) = if test_mode {
        let relative = entry.strip_prefix(dir).unwrap_or(entry.as_path());
        let stem = relative
            .file_name()
            .and_then(|name| name.to_str())
            .map_or(project_name.as_str(), |name| {
                name.trim_end_matches(".tyr").trim_end_matches(".test")
            })
            .to_string();
        let test_dir = match relative.parent() {
            Some(parent) => target_dir.join("test/files").join(parent),
            None => target_dir.join("test/files"),
        };
        fs::create_dir_all(&test_dir).unwrap();
        (test_dir, stem)
    } else {
        let profile_dir = target_dir.join(profile);
        fs::create_dir_all(&profile_dir).unwrap();
        (profile_dir, project_name.clone())
    };

    let ll_stem = artifact_dir.join(&artifact_stem);
    let ll_path = format!("{}.ll", ll_stem.display());

    let database_target = config
        .database
        .as_ref()
        .map(|database| database.runtime_target(dir))
        .transpose()
        .unwrap_or_else(|error| {
            eprintln!("error: {error}");
            process::exit(1);
        });
    codegen::compile_with_runtime_options(
        &program,
        project_name,
        &ll_stem.to_string_lossy(),
        optimized,
        env_schema.as_ref(),
        sealed_env.as_ref(),
        compile_target,
        worker_threads,
        config.development.https,
        database_target.as_deref(),
    )
    .unwrap_or_else(|e| {
        eprintln!("error[codegen]: {e}");
        process::exit(1);
    });

    let output_path = artifact_dir.join(&artifact_stem);
    let binary_path = if compile_target == codegen::CompileTarget::Native {
        crate::platform::executable_path(&output_path)
    } else {
        output_path
    };

    match compile_target {
        codegen::CompileTarget::Native => {
            let clang = find_clang();
            let mut clang_command = process::Command::new(&clang);
            clang_command.arg(&ll_path);
            if optimized {
                compile::configure_release_debug_stripping(&mut clang_command);
            }
            compile::configure_clang_optimization(&mut clang_command, &clang, optimized);
            let Some(runtime) = find_runtime_library(optimized) else {
                eprintln!(
                    "{}",
                    crate::platform::missing_runtime_library_error(optimized)
                );
                process::exit(1);
            };
            clang_command.arg(runtime);
            if let Err(message) =
                crate::platform::configure_runtime_system_libraries(&mut clang_command, &clang)
            {
                eprintln!("error: {message}");
                process::exit(1);
            }
            compile::configure_sanitizer_linking(&mut clang_command, &clang);
            if let Err(message) =
                compile::configure_pgo(&mut clang_command, pgo, &target_dir, &clang)
            {
                eprintln!("{message}");
                process::exit(1);
            }
            crate::platform::configure_clang_output(
                &mut clang_command,
                &clang,
                binary_path.as_os_str(),
            );
            compile::configure_dead_code_stripping(&mut clang_command, &clang);
            if let Err(message) = crate::platform::run_clang_link(&mut clang_command, &clang) {
                eprintln!("{message}");
                process::exit(1);
            }
        }
        codegen::CompileTarget::Wasm => {
            let obj_path = format!("{}.o", ll_stem.display());
            let wasm_path = target_dir.join(format!("{project_name}.wasm"));

            let llc = find_llc();
            let mut llc_command = process::Command::new(&llc);
            llc_command.args(["--mtriple=wasm32-unknown-unknown", "--filetype=obj"]);
            llc_command.arg(&ll_path);
            llc_command.args(["-o", &obj_path]);
            if optimized {
                llc_command.args(["-O3"]);
            }
            let status = llc_command.status().unwrap_or_else(|error| {
                eprintln!(
                    "{}",
                    llvm_tool_start_error("LLVM code generator", &llc, "TYRUS_LLC", &error)
                );
                process::exit(1);
            });
            if !status.success() {
                eprintln!("error: llc failed to compile IR to WASM object");
                process::exit(1);
            }

            let wasm_ld = find_wasm_ld();
            let mut ld_command = process::Command::new(&wasm_ld);
            ld_command.arg(&obj_path);
            ld_command.arg("--no-entry");
            // Export only what the host actually calls, and drop everything the
            // program does not reach. `--export-dynamic` exports every symbol in
            // the runtime, which both publishes the whole internal C ABI to the
            // page and pins every function against garbage collection.
            ld_command.args([
                "--export=main",
                "--export=tyrus_playground_stdout_ptr",
                "--export=tyrus_playground_stdout_len",
                "--export=tyrus_playground_stderr_ptr",
                "--export=tyrus_playground_stderr_len",
                "--export=tyrus_playground_clear",
                "--gc-sections",
                "--strip-all",
            ]);
            ld_command.args([
                "--import-memory",
                "--initial-memory=1048576",
                "--max-memory=8388608",
            ]);
            ld_command.arg("--fatal-warnings");
            let undefined_path = target_dir.join("wasm-host-imports.txt");
            if fs::write(&undefined_path, "tyrus_host_now_millis\n").is_ok() {
                ld_command.arg(format!(
                    "--allow-undefined-file={}",
                    undefined_path.to_string_lossy()
                ));
            }
            // Link against the WASM runtime staticlib if available.
            if let Some(wasm_runtime) = find_wasm_runtime_library() {
                ld_command.arg(&wasm_runtime);
            }
            let wasm_arg = wasm_path.to_string_lossy().to_string();
            ld_command.args(["-o", &wasm_arg]);
            let status = ld_command.status().unwrap_or_else(|error| {
                eprintln!(
                    "{}",
                    llvm_tool_start_error("WebAssembly linker", &wasm_ld, "TYRUS_WASM_LD", &error)
                );
                process::exit(1);
            });
            if !status.success() {
                eprintln!("error: wasm-ld failed to link WASM object");
                process::exit(1);
            }

            let _ = fs::remove_file(&obj_path);

            return wasm_path;
        }
    }

    if config.project.target.as_deref() == Some("web") {
        emit_web_artifacts(
            &target_dir,
            &artifact_dir,
            dir,
            &program,
            env_schema.as_ref(),
            env_sealed,
            optimized,
            dev_web_inspector,
            tailwind_cli.as_deref(),
        );
    }

    eprintln!("  Finished → {}", binary_path.display());
    binary_path
}

fn minify_js(src: &str) -> String {
    fn is_word(ch: char) -> bool {
        ch.is_alphanumeric() || ch == '_' || ch == '$' || !ch.is_ascii()
    }

    fn needs_separator(left: char, right: char) -> bool {
        if is_word(left) && is_word(right) {
            return true;
        }
        if left.is_ascii_digit() && right == '.' || left == '.' && right.is_ascii_digit() {
            return true;
        }
        matches!(
            (left, right),
            ('+', '+')
                | ('-', '-')
                | ('/', '/')
                | ('/', '*')
                | ('?', '?')
                | ('?', '.')
                | ('*', '*')
                | ('=', '>')
                | ('=', '=')
                | ('!', '=')
                | ('<', '=')
                | ('>', '=')
                | ('&', '&')
                | ('|', '|')
                | ('<', '<')
                | ('>', '>')
        )
    }

    fn consume_quoted(chars: &[char], start: usize, quote: char) -> usize {
        let mut index = start + 1;
        while index < chars.len() {
            if chars[index] == '\\' {
                index = (index + 2).min(chars.len());
            } else if chars[index] == quote {
                return index + 1;
            } else {
                index += 1;
            }
        }
        index
    }

    fn consume_template(chars: &[char], start: usize) -> usize {
        let mut index = start + 1;
        while index < chars.len() {
            match chars[index] {
                '\\' => index = (index + 2).min(chars.len()),
                '`' => return index + 1,
                '$' if chars.get(index + 1) == Some(&'{') => {
                    index = consume_template_expression(chars, index + 2);
                }
                _ => index += 1,
            }
        }
        index
    }

    fn consume_template_expression(chars: &[char], start: usize) -> usize {
        let mut index = start;
        let mut depth = 1usize;
        let mut previous = String::new();
        while index < chars.len() {
            let ch = chars[index];
            let next = chars.get(index + 1).copied().unwrap_or('\0');
            if ch == '\'' || ch == '"' {
                let end = consume_quoted(chars, index, ch);
                previous = "value".to_string();
                index = end;
                continue;
            }
            if ch == '`' {
                index = consume_template(chars, index);
                previous = "value".to_string();
                continue;
            }
            if ch == '/' && next == '/' {
                index += 2;
                while index < chars.len() && chars[index] != '\n' && chars[index] != '\r' {
                    index += 1;
                }
                continue;
            }
            if ch == '/' && next == '*' {
                index += 2;
                while index + 1 < chars.len() && !(chars[index] == '*' && chars[index + 1] == '/') {
                    index += 1;
                }
                index = (index + 2).min(chars.len());
                continue;
            }
            if ch == '/' && regex_can_start(&previous) {
                index += 1;
                let mut in_class = false;
                while index < chars.len() {
                    match chars[index] {
                        '\\' => index = (index + 2).min(chars.len()),
                        '[' => {
                            in_class = true;
                            index += 1;
                        }
                        ']' => {
                            in_class = false;
                            index += 1;
                        }
                        '/' if !in_class => {
                            index += 1;
                            while index < chars.len() && chars[index].is_ascii_alphabetic() {
                                index += 1;
                            }
                            break;
                        }
                        '\n' | '\r' => break,
                        _ => index += 1,
                    }
                }
                previous = "value".to_string();
                continue;
            }
            if ch == '{' {
                depth += 1;
                previous = "{".to_string();
            } else if ch == '}' {
                depth -= 1;
                if depth == 0 {
                    return index + 1;
                }
                previous = "}".to_string();
            } else if is_word(ch) {
                let token_start = index;
                index += 1;
                while index < chars.len() && is_word(chars[index]) {
                    index += 1;
                }
                previous = chars[token_start..index].iter().collect();
                continue;
            } else if !ch.is_whitespace() {
                previous = ch.to_string();
            }
            index += 1;
        }
        index
    }

    fn regex_can_start(previous: &str) -> bool {
        previous.is_empty()
            || matches!(
                previous,
                "(" | "["
                    | "{"
                    | ":"
                    | ","
                    | ";"
                    | "="
                    | "!"
                    | "?"
                    | "&&"
                    | "||"
                    | "??"
                    | "+"
                    | "-"
                    | "*"
                    | "%"
                    | "&"
                    | "|"
                    | "^"
                    | "~"
                    | "<"
                    | ">"
                    | "return"
                    | "throw"
                    | "case"
                    | "delete"
                    | "typeof"
                    | "void"
                    | "new"
                    | "in"
                    | "of"
                    | "yield"
                    | "await"
                    | "else"
                    | "do"
            )
    }

    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut index = 0;
    let mut previous_token = String::new();
    let mut pending_space = false;
    let mut pending_newline = false;

    while index < chars.len() {
        let ch = chars[index];
        let next = chars.get(index + 1).copied().unwrap_or('\0');

        if ch.is_whitespace() {
            pending_newline |= ch == '\n' || ch == '\r';
            pending_space = true;
            index += 1;
            continue;
        }
        if ch == '/' && next == '/' {
            index += 2;
            while index < chars.len() && chars[index] != '\n' && chars[index] != '\r' {
                index += 1;
            }
            pending_space = true;
            continue;
        }
        if ch == '/' && next == '*' {
            index += 2;
            while index + 1 < chars.len() && !(chars[index] == '*' && chars[index + 1] == '/') {
                pending_newline |= chars[index] == '\n' || chars[index] == '\r';
                index += 1;
            }
            index = (index + 2).min(chars.len());
            pending_space = true;
            continue;
        }

        let start = index;
        if ch == '`' {
            index = consume_template(&chars, index);
        } else if ch == '\'' || ch == '"' {
            index = consume_quoted(&chars, index, ch);
        } else if ch == '/' && regex_can_start(&previous_token) {
            index += 1;
            let mut in_class = false;
            while index < chars.len() {
                match chars[index] {
                    '\\' => index = (index + 2).min(chars.len()),
                    '[' => {
                        in_class = true;
                        index += 1;
                    }
                    ']' => {
                        in_class = false;
                        index += 1;
                    }
                    '/' if !in_class => {
                        index += 1;
                        while index < chars.len() && chars[index].is_ascii_alphabetic() {
                            index += 1;
                        }
                        break;
                    }
                    '\n' | '\r' => break,
                    _ => index += 1,
                }
            }
        } else if is_word(ch) {
            index += 1;
            while index < chars.len() && is_word(chars[index]) {
                index += 1;
            }
        } else {
            index += 1;
        }

        let token: String = chars[start..index].iter().collect();
        if pending_newline && !out.is_empty() {
            out.push('\n');
        } else if pending_space
            && let (Some(left), Some(right)) = (out.chars().last(), token.chars().next())
            && needs_separator(left, right)
        {
            out.push(' ');
        }
        out.push_str(&token);
        previous_token = token;
        pending_space = false;
        pending_newline = false;
    }

    if pending_newline && !out.is_empty() {
        out.push('\n');
    }
    out
}

fn minify_css(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut in_comment = false;
    let mut quote = None;
    let mut escaped = false;
    let mut pending_space = false;
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        let next = if i + 1 < chars.len() {
            chars[i + 1]
        } else {
            '\0'
        };

        if let Some(delimiter) = quote {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == delimiter {
                quote = None;
            }
            i += 1;
            continue;
        }

        if in_comment {
            if ch == '*' && next == '/' {
                in_comment = false;
                pending_space = true;
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }

        if ch == '/' && next == '*' {
            in_comment = true;
            i += 2;
            continue;
        }

        if ch == '\'' || ch == '"' {
            if pending_space && out.chars().last().is_some_and(char::is_alphanumeric) {
                out.push(' ');
            }
            pending_space = false;
            quote = Some(ch);
            out.push(ch);
            i += 1;
            continue;
        }

        if ch.is_whitespace() {
            pending_space = true;
            i += 1;
            continue;
        }

        if pending_space {
            let trim_before = matches!(ch, '{' | '}' | ';' | ',' | '>');
            let trim_after = out
                .chars()
                .last()
                .is_some_and(|previous| matches!(previous, '{' | ':' | ';' | ',' | '>'));
            let separator_required = out.chars().last().is_some_and(|previous| {
                previous.is_alphanumeric()
                    || ch.is_alphanumeric()
                    || matches!(previous, '+' | '-')
                    || matches!(ch, '+' | '-')
                    || matches!(previous, '.' | ')')
                    || ch == '.'
            });
            if !trim_before && !trim_after && separator_required {
                out.push(' ');
            }
            pending_space = false;
        }
        out.push(ch);
        i += 1;
    }
    out.trim().to_string()
}

fn emit_web_artifacts(
    target_dir: &Path,
    artifact_dir: &Path,
    dir: &Path,
    program: &tyrus_core::ast::Program,
    env_schema: Option<&tyrus_core::env::EnvSchema>,
    env_sealed: bool,
    release: bool,
    dev_web_inspector: bool,
    tailwind_cli: Option<&Path>,
) {
    let public_env = match env_schema {
        Some(schema) => {
            tyrus_core::env::resolve_web_public_env(schema, env_sealed).unwrap_or_else(|error| {
                eprintln!("error: {error}");
                process::exit(1);
            })
        }
        None => Vec::new(),
    };
    let bundle = web::emit_web_bundle_with_devtools(program, dir, &public_env, dev_web_inspector)
        .unwrap_or_else(|error| {
            eprintln!("error: {error}");
            process::exit(1);
        });
    let css = if let Some(cli) = tailwind_cli {
        crate::tailwind::compile_css(cli, dir, &target_dir.join("web"), &bundle.css, release)
            .unwrap_or_else(|error| {
                eprintln!("error: {error}");
                process::exit(1);
            })
    } else {
        bundle.css.clone()
    };
    let (js, css) = if release {
        (minify_js(&bundle.app_js), minify_css(&css))
    } else {
        (bundle.app_js.clone(), css)
    };
    let chunks = bundle
        .chunks
        .iter()
        .map(|chunk| {
            (
                chunk.file_name.clone(),
                if release {
                    minify_js(&chunk.source)
                } else {
                    chunk.source.clone()
                },
            )
        })
        .collect::<Vec<_>>();
    let chunk_css = bundle
        .chunks
        .iter()
        .filter_map(|chunk| {
            Some((
                chunk.css_file_name.clone()?,
                chunk.css_source.as_ref().map(|css| {
                    if release {
                        minify_css(css)
                    } else {
                        css.clone()
                    }
                })?,
            ))
        })
        .collect::<Vec<_>>();

    let web_dir = target_dir.join("web");
    let _ = fs::create_dir_all(&web_dir);
    let app_js = web_dir.join("app.js");
    let _ = fs::write(&app_js, &js);
    let debug_app_js = artifact_dir.join("app.js");
    let _ = fs::write(&debug_app_js, &js);
    write_web_chunks(&web_dir, &chunks);
    write_web_chunks(artifact_dir, &chunks);
    write_web_css_chunks(&web_dir, &chunk_css);
    write_web_css_chunks(artifact_dir, &chunk_css);
    let source_maps = bundle
        .chunks
        .iter()
        .map(|chunk| (chunk.file_name.clone(), chunk.source_map.as_deref()))
        .collect::<Vec<_>>();
    write_web_source_maps(&web_dir, bundle.source_map.as_deref(), &source_maps);
    write_web_source_maps(artifact_dir, bundle.source_map.as_deref(), &source_maps);

    if !css.is_empty() {
        let app_css = web_dir.join("app.css");
        let _ = fs::write(&app_css, &css);
        let debug_app_css = artifact_dir.join("app.css");
        let _ = fs::write(&debug_app_css, &css);
    }

    let dist_dir = dir.join("dist");
    let _ = fs::create_dir_all(&dist_dir);
    write_lucide_license(program, &dist_dir);
    write_web_chunks(&dist_dir, &chunks);
    write_web_css_chunks(&dist_dir, &chunk_css);
    write_web_source_maps(&dist_dir, bundle.source_map.as_deref(), &source_maps);
    match web::emit_module_graph_manifest_with_chunks(program, &bundle.chunks) {
        Ok(manifest) => {
            write_web_artifact(&web_dir.join("module-graph.json"), &manifest, false);
            write_web_artifact(&artifact_dir.join("module-graph.json"), &manifest, false);
            write_web_artifact(&dist_dir.join("module-graph.json"), &manifest, true);
        }
        Err(error) => eprintln!("warning: {error}"),
    }
    let dist_app_js = dist_dir.join("app.js");
    if let Err(e) = fs::write(&dist_app_js, &js) {
        eprintln!("warning: could not write `{}`: {e}", dist_app_js.display());
    } else {
        eprintln!("  Generated → {}", dist_app_js.display());
    }

    if !css.is_empty() {
        let dist_app_css = dist_dir.join("app.css");
        if let Err(e) = fs::write(&dist_app_css, &css) {
            eprintln!("warning: could not write `{}`: {e}", dist_app_css.display());
        } else {
            eprintln!("  Generated → {}", dist_app_css.display());
        }
    }

    let public_dir = dir.join("public");
    if public_dir.is_dir() {
        let dist_public = dist_dir.join("public");
        let _ = copy_dir_all(&public_dir, &dist_public);
    }

    let source_html_path = dir.join("index.html");
    if source_html_path.is_file() {
        if let Ok(content) = fs::read_to_string(&source_html_path) {
            let rewritten = content
                .replace("./target/web/app.js", "./app.js")
                .replace("target/web/app.js", "./app.js")
                .replace("./target/web/app.css", "./app.css")
                .replace("target/web/app.css", "./app.css");
            let dist_index = dist_dir.join("index.html");
            if let Err(e) = fs::write(&dist_index, rewritten) {
                eprintln!("warning: could not write `{}`: {e}", dist_index.display());
            } else {
                eprintln!("  Generated → {}", dist_index.display());
            }
        }
    }

    let wasm_src_dir = dir.join("src/wasm");
    if wasm_src_dir.is_dir() {
        compile_wasm_folder(&wasm_src_dir, target_dir, dir, &dist_dir);
    }
}

fn write_web_chunks(root: &Path, chunks: &[(String, String)]) {
    let chunk_dir = root.join("chunks");
    let expected = chunks
        .iter()
        .map(|(file_name, _)| file_name.as_str())
        .collect::<std::collections::HashSet<_>>();
    if let Ok(entries) = fs::read_dir(&chunk_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let is_stale_js = entry
                .file_type()
                .map(|kind| kind.is_file())
                .unwrap_or(false)
                && path.extension().is_some_and(|extension| extension == "js")
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| !expected.contains(name));
            if is_stale_js {
                if let Err(error) = fs::remove_file(&path) {
                    eprintln!(
                        "warning: could not remove stale chunk `{}`: {error}",
                        path.display()
                    );
                }
            }
        }
    }
    for (file_name, source) in chunks {
        let path = chunk_dir.join(file_name);
        if let Some(parent) = path.parent() {
            if let Err(error) = fs::create_dir_all(parent) {
                eprintln!("warning: could not create `{}`: {error}", parent.display());
                continue;
            }
        }
        if let Err(error) = fs::write(&path, source) {
            eprintln!("warning: could not write `{}`: {error}", path.display());
        } else {
            eprintln!("  Generated → {}", path.display());
        }
    }
}

fn write_web_source_maps(root: &Path, app_map: Option<&str>, chunks: &[(String, Option<&str>)]) {
    let app_path = root.join("app.js.map");
    if let Some(source) = app_map {
        if let Err(error) = fs::write(&app_path, source) {
            eprintln!("warning: could not write `{}`: {error}", app_path.display());
        }
    } else if app_path.exists() {
        let _ = fs::remove_file(app_path);
    }
    let chunk_dir = root.join("chunks");
    let expected = chunks
        .iter()
        .filter(|(_, map)| map.is_some())
        .map(|(name, _)| format!("{name}.map"))
        .collect::<std::collections::HashSet<_>>();
    if let Ok(entries) = fs::read_dir(&chunk_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let stale = entry.file_type().is_ok_and(|kind| kind.is_file())
                && path.extension().is_some_and(|extension| extension == "map")
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| !expected.contains(name));
            if stale {
                let _ = fs::remove_file(path);
            }
        }
    }
    for (name, source) in chunks {
        let Some(source) = source else {
            continue;
        };
        let path = chunk_dir.join(format!("{name}.map"));
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(error) = fs::write(&path, source) {
            eprintln!("warning: could not write `{}`: {error}", path.display());
        }
    }
}

fn write_web_css_chunks(root: &Path, chunks: &[(String, String)]) {
    let chunk_dir = root.join("chunks");
    let expected = chunks
        .iter()
        .map(|(file_name, _)| file_name.as_str())
        .collect::<std::collections::HashSet<_>>();
    if let Ok(entries) = fs::read_dir(&chunk_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let is_stale_css = entry
                .file_type()
                .map(|kind| kind.is_file())
                .unwrap_or(false)
                && path.extension().is_some_and(|extension| extension == "css")
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| !expected.contains(name));
            if is_stale_css {
                if let Err(error) = fs::remove_file(&path) {
                    eprintln!(
                        "warning: could not remove stale chunk stylesheet `{}`: {error}",
                        path.display()
                    );
                }
            }
        }
    }
    for (file_name, source) in chunks {
        let path = chunk_dir.join(file_name);
        if let Some(parent) = path.parent() {
            if let Err(error) = fs::create_dir_all(parent) {
                eprintln!("warning: could not create `{}`: {error}", parent.display());
                continue;
            }
        }
        if let Err(error) = fs::write(&path, source) {
            eprintln!("warning: could not write `{}`: {error}", path.display());
        }
    }
}

fn write_web_artifact(path: &Path, contents: &str, report_success: bool) {
    if let Some(parent) = path.parent() {
        if let Err(error) = fs::create_dir_all(parent) {
            eprintln!("warning: could not create `{}`: {error}", parent.display());
            return;
        }
    }
    if let Err(error) = fs::write(path, contents) {
        eprintln!("warning: could not write `{}`: {error}", path.display());
    } else if report_success {
        eprintln!("  Generated → {}", path.display());
    }
}

fn write_lucide_license(program: &tyrus_core::ast::Program, dist_dir: &Path) {
    let includes_icons = program
        .module_graph
        .iter()
        .flat_map(|module| &module.imports)
        .any(|import| import.source == "tyrus:icons/lucide" && !import.imported_targets.is_empty());
    let license_path = dist_dir.join("licenses/lucide-LICENSE.txt");
    if includes_icons {
        write_web_artifact(
            &license_path,
            include_str!("../project/assets/lucide-LICENSE.txt"),
            false,
        );
    } else if license_path.is_file() {
        let _ = fs::remove_file(license_path);
    }
}

fn compile_wasm_folder(
    wasm_src_dir: &Path,
    target_dir: &Path,
    project_dir: &Path,
    dist_dir: &Path,
) {
    let Ok(entries) = fs::read_dir(wasm_src_dir) else {
        return;
    };

    let web_dir = target_dir.join("web");
    let _ = fs::create_dir_all(&web_dir);

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("tyr") {
            continue;
        }
        let stem = match path.file_stem().and_then(|s| s.to_str()) {
            Some(s) => s,
            None => continue,
        };
        let wasm_program = match tyrus_core::module_loader::load_program(&path, None) {
            Ok(p) => p,
            Err(e) => {
                eprintln!(
                    "warning: could not load wasm source `{}`: {e}",
                    path.display()
                );
                continue;
            }
        };

        let mut exports = Vec::new();
        for item in &wasm_program.items {
            if let tyrus_core::ast::Item::FnDecl { name, .. } = item {
                exports.push(name.clone());
            }
        }
        for export_decl in &wasm_program.exports {
            if let Some(name) = export_decl.exported_name() {
                if !exports.contains(&name.to_string()) {
                    exports.push(name.to_string());
                }
            }
        }

        let ll_path = web_dir.join(format!("{stem}.ll"));
        let obj_path = web_dir.join(format!("{stem}.o"));
        let wasm_file_name = format!("{stem}.wasm");
        let public_wasm_dir = project_dir.join("public").join("wasm");
        let _ = fs::create_dir_all(&public_wasm_dir);
        let wasm_public_path = public_wasm_dir.join(&wasm_file_name);

        let ll_stem = web_dir.join(stem);
        if let Err(e) = codegen::compile_with_runtime_options(
            &wasm_program,
            stem,
            &ll_stem.to_string_lossy(),
            true,
            None,
            None,
            codegen::CompileTarget::Wasm,
            Some(1),
            false,
            None,
        ) {
            eprintln!(
                "warning: could not compile `{}` to WASM IR: {e}",
                path.display()
            );
            continue;
        }

        let llc = find_llc();
        let mut llc_cmd = process::Command::new(&llc);
        llc_cmd.args(["--mtriple=wasm32-unknown-unknown", "--filetype=obj", "-O3"]);
        llc_cmd.arg(&ll_path);
        llc_cmd.args(["-o", &obj_path.to_string_lossy().to_string()]);
        let llc_ok = llc_cmd.status().map(|s| s.success()).unwrap_or(false);
        if !llc_ok {
            eprintln!("warning: llc failed for `{}`", path.display());
            continue;
        }

        let wasm_ld = find_wasm_ld();
        let mut ld_cmd = process::Command::new(&wasm_ld);
        ld_cmd.arg(&obj_path);
        if let Some(wasm_runtime) = find_wasm_runtime_library() {
            ld_cmd.arg(&wasm_runtime);
        }
        ld_cmd.arg("--no-entry");
        ld_cmd.arg("--strip-all");
        ld_cmd.arg("--allow-undefined");
        for exp in &exports {
            ld_cmd.arg(format!("--export={exp}"));
        }
        ld_cmd.args(["-o", &wasm_public_path.to_string_lossy().to_string()]);
        let ld_ok = ld_cmd.status().map(|s| s.success()).unwrap_or(false);
        if ld_ok {
            let dist_public_wasm = dist_dir.join("public").join("wasm");
            let _ = fs::create_dir_all(&dist_public_wasm);
            let _ = fs::copy(&wasm_public_path, dist_public_wasm.join(&wasm_file_name));

            let _ = fs::copy(&wasm_public_path, web_dir.join(&wasm_file_name));

            // Clean up any legacy files in src/wasm, dist/wasm or root public/
            let _ = fs::remove_file(wasm_src_dir.join(&wasm_file_name));
            let _ = fs::remove_file(project_dir.join("public").join(&wasm_file_name));
            let _ = fs::remove_file(dist_dir.join(&wasm_file_name));
            let _ = fs::remove_file(dist_dir.join("wasm").join(&wasm_file_name));
            let _ = fs::remove_dir(dist_dir.join("wasm"));

            eprintln!(
                "  Compiled WASM → {} (exports: {})",
                wasm_public_path.display(),
                exports.join(", ")
            );
        } else {
            eprintln!("warning: wasm-ld failed for `{}`", path.display());
        }

        let _ = fs::remove_file(&obj_path);
        let _ = fs::remove_file(&ll_path);
    }
}

fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_all(&from, &to)?;
        } else {
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

pub(super) fn parse_run_args(
    args: &[String],
) -> Result<(Option<PathBuf>, bool, bool, Vec<String>), String> {
    let separator = args.iter().position(|arg| arg == "--");
    let compiler_args = &args[..separator.unwrap_or(args.len())];
    let forwarded = separator
        .map(|index| args[index + 1..].to_vec())
        .unwrap_or_default();
    let mut entry = None;
    let mut release = false;
    let mut rotate_seal_key = false;

    let mut skip_next = false;
    for arg in compiler_args {
        if skip_next {
            skip_next = false;
            continue;
        }
        match arg.as_str() {
            "--release" => release = true,
            "--rotate-seal-key" => rotate_seal_key = true,
            "--compile-target" => {
                skip_next = true;
            }
            "--sandbox" => {}
            _ if arg.starts_with('-') => return Err(format!("unknown option `{arg}`")),
            _ if entry.is_some() => {
                return Err("only one standalone entry file may be specified".to_string());
            }
            _ => entry = Some(PathBuf::from(arg)),
        }
    }

    Ok((entry, release, rotate_seal_key, forwarded))
}

/// The runtime staticlib to link, preferring one built with the same
/// optimization profile the user asked for.
///
/// Cross-language LTO is intentionally disabled until the Rust and Clang
/// toolchains are verified to exchange compatible bitcode on every target.
/// Release builds use the optimized native archive from the sibling
/// `target/release` profile when the compiler runs from a development checkout.
///
/// Measured on a loop of 300 000 awaited async calls: 4,63 s against 0,40 s,
/// **11,6×**, from that one difference. Every benchmark run out of a
/// development checkout was measuring the debug runtime.
pub(super) fn find_runtime_library(optimized: bool) -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("TYRUS_RUNTIME_LIB").map(PathBuf::from)
        && path.is_file()
    {
        return Some(path);
    }
    let executable = std::env::current_exe().ok()?;
    let executable_dir = executable.parent()?;
    let candidates = runtime_library_candidates(executable_dir, optimized);
    let chosen = candidates
        .into_iter()
        .find(|path| path.is_file())
        .or_else(|| find_development_runtime_library(executable_dir))?;
    if optimized && runtime_library_is_unoptimized(&chosen) {
        eprintln!(
            "  note: linking an unoptimized runtime ({}); run `cargo build --release -p tyrus-runtime` for a representative release build",
            chosen.display()
        );
    }
    Some(chosen)
}

pub(super) fn runtime_library_candidates(executable_dir: &Path, optimized: bool) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if optimized && let Some(profiles) = executable_dir.parent() {
        candidates.extend(crate::platform::runtime_library_candidates(
            &profiles.join("release"),
            "tyrus_runtime",
        ));
    }
    candidates.extend(crate::platform::runtime_library_candidates(
        executable_dir,
        "tyrus_runtime",
    ));
    candidates.extend(crate::platform::runtime_library_candidates(
        &executable_dir.join("../lib/tyrus"),
        "tyrus_runtime",
    ));
    candidates
}

/// Whether the staticlib sits directly in a Cargo `debug/` profile directory.
///
/// Path-shaped on purpose: the archive itself carries no profile marker. Only
/// the directory holding it is read, never the whole path, an ancestor may be
/// named `debug` for unrelated reasons. An installed compiler never reaches
/// here anyway: its staticlib answers as the first candidate, from a directory
/// named neither `debug` nor `release`.
pub(super) fn runtime_library_is_unoptimized(path: &Path) -> bool {
    path.parent()
        .and_then(Path::file_name)
        .is_some_and(|directory| directory == "debug")
}

pub(super) fn find_development_runtime_library(executable_dir: &Path) -> Option<PathBuf> {
    let deps = executable_dir.join("deps");
    let mut candidates = std::fs::read_dir(deps)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| crate::platform::is_hashed_runtime_library(path, "tyrus_runtime"))
        .filter_map(|path| {
            let modified = path.metadata().ok()?.modified().ok()?;
            Some((modified, path))
        })
        .collect::<Vec<_>>();
    candidates.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
    candidates.pop().map(|(_, path)| path)
}

pub(super) fn find_clang() -> String {
    crate::platform::find_llvm_tool(
        std::env::var_os("TYRUS_CLANG"),
        option_env!("TYRUS_TOOLCHAIN_CLANG"),
        &[
            "clang-23", "clang-22", "clang-21", "clang-20", "clang-19", "clang-18", "clang",
        ],
    )
}

pub(super) fn find_llc() -> String {
    crate::platform::find_llvm_tool(
        std::env::var_os("TYRUS_LLC"),
        option_env!("TYRUS_TOOLCHAIN_LLC"),
        &[
            "llc-23", "llc-22", "llc-21", "llc-20", "llc-19", "llc-18", "llc",
        ],
    )
}

pub(super) fn find_wasm_ld() -> String {
    crate::platform::find_llvm_tool(
        std::env::var_os("TYRUS_WASM_LD"),
        option_env!("TYRUS_TOOLCHAIN_WASM_LD"),
        &[
            "wasm-ld-23",
            "wasm-ld-22",
            "wasm-ld-17",
            "wasm-ld-16",
            "wasm-ld",
        ],
    )
}

/// Find the WASM runtime staticlib for linking.
pub(super) fn find_wasm_runtime_library() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("TYRUS_WASM_RUNTIME_LIB").map(PathBuf::from)
        && path.is_file()
    {
        return Some(path);
    }
    let executable = std::env::current_exe().ok()?;
    let executable_dir = executable.parent()?;
    let target_dir = executable_dir.parent()?;
    let candidates = [
        target_dir.join("wasm32-unknown-unknown/release/libtyrus_runtime_wasm.a"),
        target_dir.join("wasm32-unknown-unknown/debug/libtyrus_runtime_wasm.a"),
    ];
    candidates.into_iter().find(|path| path.is_file())
}

fn llvm_tool_start_error(
    component: &str,
    executable: &str,
    override_name: &str,
    error: &std::io::Error,
) -> String {
    format!(
        "error: could not start {component} `{executable}` ({error}); install LLVM 23.1.1, set `LLVM_SYS_231_PREFIX` to its installation directory or `{override_name}` to the executable path"
    )
}

#[cfg(test)]
mod tests {
    use super::{
        llvm_tool_start_error, minify_css, minify_js, write_lucide_license, write_web_source_maps,
    };

    #[test]
    fn web_source_map_artifacts_are_written_and_stale_maps_are_removed() {
        let root =
            std::env::temp_dir().join(format!("tyrus-web-map-artifacts-{}", std::process::id()));
        let chunk_dir = root.join("chunks");
        std::fs::create_dir_all(&chunk_dir).unwrap();
        std::fs::write(chunk_dir.join("Stale.js.map"), "{}").unwrap();
        write_web_source_maps(
            &root,
            Some("{\"version\":3}"),
            &[("Route.js".to_string(), Some("{\"version\":3}"))],
        );
        assert_eq!(
            std::fs::read_to_string(root.join("app.js.map")).unwrap(),
            "{\"version\":3}"
        );
        assert_eq!(
            std::fs::read_to_string(chunk_dir.join("Route.js.map")).unwrap(),
            "{\"version\":3}"
        );
        assert!(!chunk_dir.join("Stale.js.map").exists());
        write_web_source_maps(&root, None, &[]);
        assert!(!root.join("app.js.map").exists());
        assert!(!chunk_dir.join("Route.js.map").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn javascript_minifier_compacts_code_and_preserves_line_boundaries() {
        let source =
            "// banner\nconst value = 1; /* explanation */\nconst label = \"hello world\";\n";
        assert_eq!(
            minify_js(source),
            "const value=1;\nconst label=\"hello world\";\n"
        );
        let icon = r#"const icon = (props = {}) => h("svg", { width: width ?? size ?? 18 }, h("path", { d: "M5 12h14" }));"#;
        let minified_icon = minify_js(icon);
        assert!(minified_icon.contains("h(\"svg\""));
        assert!(minified_icon.contains("d:\"M5 12h14\""));
    }

    #[test]
    fn lucide_license_is_added_only_when_an_icon_is_imported() {
        use tyrus_core::ast::{ModuleGraphImport, ModuleGraphModule, Program};

        let root =
            std::env::temp_dir().join(format!("tyrus-web-lucide-license-{}", std::process::id()));
        let license = root.join("licenses/lucide-LICENSE.txt");
        std::fs::create_dir_all(&root).unwrap();
        let mut program = Program {
            imports: Vec::new(),
            exports: Vec::new(),
            items: Vec::new(),
            auto_route_exports: Vec::new(),
            module_graph: vec![ModuleGraphModule {
                path: "src/main.tyr".into(),
                item_range: 0..0,
                imports: vec![ModuleGraphImport {
                    source: "tyrus:icons/lucide".into(),
                    resolved_path: None,
                    is_type_only: false,
                    imported_targets: vec!["__tyrus_module_lucide_minus".into()],
                }],
                exports: Vec::new(),
            }],
        };
        write_lucide_license(&program, &root);
        let contents = std::fs::read_to_string(&license).unwrap();
        assert!(contents.contains("ISC License"));
        assert!(contents.contains("MIT License"));

        program.module_graph[0].imports[0].imported_targets.clear();
        write_lucide_license(&program, &root);
        assert!(!license.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn javascript_minifier_preserves_regex_and_template_contents() {
        let source =
            "const pattern = /https?:\\/\\//g;\nconst text = `path // ${value} /* kept */`;\n";
        assert_eq!(
            minify_js(source),
            "const pattern=/https?:\\/\\//g;\nconst text=`path // ${value} /* kept */`;\n"
        );
    }

    #[test]
    fn javascript_minifier_preserves_nested_template_expressions() {
        let source = "const text = `outer ${`inner ${value}`} end`;\n";
        assert_eq!(
            minify_js(source),
            "const text=`outer ${`inner ${value}`} end`;\n"
        );
    }

    #[test]
    fn javascript_minifier_keeps_separators_between_adjacent_tokens() {
        assert_eq!(
            minify_js("return value;\na + +b;\n"),
            "return value;\na+ +b;\n"
        );
    }

    #[test]
    fn css_minifier_preserves_string_contents_and_comment_like_text() {
        assert_eq!(
            minify_css(".item { content: \"a /* b */ c\"; color: red; }"),
            ".item{content:\"a /* b */ c\";color:red;}"
        );
        assert_eq!(
            minify_css(".box { width: calc(100% - 2px); }"),
            ".box{width:calc(100% - 2px);}"
        );
        assert_eq!(
            minify_css(".card :hover { color: red; }"),
            ".card :hover{color:red;}"
        );
    }

    #[test]
    fn llvm_tool_start_errors_name_the_platform_neutral_override() {
        let error = std::io::Error::from(std::io::ErrorKind::NotFound);
        let llc = llvm_tool_start_error("LLVM code generator", "llc", "TYRUS_LLC", &error);
        assert!(llc.contains("LLVM code generator `llc`"));
        assert!(llc.contains("`TYRUS_LLC`"));
        assert!(!llc.contains("apt"));

        let linker =
            llvm_tool_start_error("WebAssembly linker", "wasm-ld", "TYRUS_WASM_LD", &error);
        assert!(linker.contains("WebAssembly linker `wasm-ld`"));
        assert!(linker.contains("`TYRUS_WASM_LD`"));
    }
}
