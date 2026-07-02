use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use rsts_codegen as codegen;
use rsts_core::{analysis, env as rsts_env, module_loader, project};
use rsts_fmt;
use rsts_lint;

// ── CLI ───────────────────────────────────────────────────────────────────────

fn usage() -> ! {
    eprintln!(
        r#"rsts — TypeScript syntax, Rust semantics

Usage:
  rsts new <name>          Create a new rsts project
  rsts info                Show project metadata
   rsts build [--release]  Compile the project in the current directory
   rsts run [--release]    Compile and run the project
   rsts fmt [--check] [--stdout] [--init] [--default] [<path>...]
                           Format source files in the project
                           --init adds any missing options to rsts-fmt.json (keeps existing)
                           --default resets rsts-fmt.json to default options
   rsts lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]
                           Lint source files in the project
                           --init adds any missing rules to rsts-lint.json (keeps existing)
                           --default resets rsts-lint.json to default severities
  rsts lsp                 Start the Language Server over stdio
  rsts --version, -v       Print version
  rsts --help, -h          Print this help
"#
    );
    process::exit(0);
}

fn main() {
    let args: Vec<String> = env::args().collect();

    match args.get(1).map(|s| s.as_str()) {
        Some("new") => {
            let name = args.get(2).unwrap_or_else(|| {
                eprintln!("error: missing project name\nUsage: rsts new <name>");
                process::exit(1);
            });
            cmd_new(name);
        }
        Some("build") => {
            let dir = env::current_dir().unwrap();
            cmd_build(&dir, args.iter().any(|arg| arg == "--release"));
        }
        Some("info") => {
            let dir = env::current_dir().unwrap();
            cmd_info(&dir);
        }
        Some("run") => {
            let dir = env::current_dir().unwrap();
            let binary = cmd_build(&dir, args.iter().any(|arg| arg == "--release"));
            cmd_run(&binary);
        }
        Some("fmt") => {
            let dir = env::current_dir().unwrap();
            if args.iter().any(|arg| arg == "--default") {
                cmd_fmt_default(&dir);
            } else if args.iter().any(|arg| arg == "--init") {
                cmd_fmt_init(&dir);
            } else {
                let check = args.iter().any(|arg| arg == "--check");
                let stdout = args.iter().any(|arg| arg == "--stdout");
                let files: Vec<&str> = args
                    .iter()
                    .skip(2)
                    .filter(|a| !a.starts_with('-'))
                    .map(|a| a.as_str())
                    .collect();
                cmd_fmt(&dir, &files, check, stdout);
            }
        }
        Some("lint") => {
            let dir = env::current_dir().unwrap();
            let args: Vec<String> = args.iter().skip(2).cloned().collect();
            cmd_lint(&dir, &args);
        }
        Some("lsp") => rsts_lsp::run(),
        Some("--version") | Some("-v") => {
            println!("rsts 0.1.0");
        }
        Some("--help") | Some("-h") | None => usage(),
        Some(other) => {
            eprintln!("error: unknown command `{other}`\nRun `rsts --help` for usage.");
            process::exit(1);
        }
    }
}

fn cmd_info(dir: &Path) {
    let config = project::load_project(dir).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });
    let project = config.project;
    let authors = if project.authors.is_empty() {
        "—".to_string()
    } else {
        project.authors.join(", ")
    };
    let description = if project.description.is_empty() {
        "—"
    } else {
        &project.description
    };

    println!("Name: {}", project.name);
    println!("Version: {}", project.version);
    println!("Description: {description}");
    println!("Authors: {authors}");
}

// ── rsts new ──────────────────────────────────────────────────────────────────

fn cmd_new(name: &str) {
    let root = Path::new(name);

    if root.exists() {
        eprintln!("error: directory `{name}` already exists");
        process::exit(1);
    }

    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("target")).unwrap();

    // rsts.json
    let config = serde_json::json!({
        "project": {
            "name": name,
            "version": "0.1.0",
            "authors": [],
            "description": ""
        },
        "build": {
            "entry": "src/main.rsts",
            "optimize": false
        },
        "scripts": {
            "fmt": "rsts fmt"
        },
        "security": {
            "envFile": ".env"
        },
        "dependencies": {}
    });

    fs::write(
        root.join("rsts.json"),
        serde_json::to_string_pretty(&config).unwrap() + "\n",
    )
    .unwrap();

    // .env — typed environment variables exposed through `process.env`.
    let env = concat!(
        "# Environment variables for this project.\n",
        "# They are typed and validated at startup; read them via `process.env`.\n",
        "#\n",
        "# Every variable needs a `@type` declaration so rsts can infer its type.\n",
        "# Validator Decorations (`@type`, `@min`, `@email`, ...) may be written\n",
        "# raw (`@type(u32)`) or inside a comment (`# @type(u32)`). Use the\n",
        "# commented form when the same .env is consumed by other tools (Docker,\n",
        "# docker-compose, dotenv), so it stays a valid plain .env file.\n",
        "@type(string, \"APP_ENV is required\")\n",
        "APP_ENV=development\n",
    );
    fs::write(root.join(".env"), env).unwrap();
    // .env.example — the mirror with values cleared, safe to commit.
    fs::write(root.join(".env.example"), rsts_env::render_env_example(env)).unwrap();

    // rsts-fmt.json
    fs::write(
        root.join("rsts-fmt.json"),
        rsts_fmt::config::default_config_json(),
    )
    .unwrap();

    // rsts-lint.json
    fs::write(
        root.join("rsts-lint.json"),
        rsts_lint::config::default_config_json(),
    )
    .unwrap();

    // src/main.rsts
    fs::write(
        root.join("src/main.rsts"),
        concat!(
            "// Welcome to rsts!\n",
            "// TypeScript syntax, Rust semantics.\n",
            "\n",
            "const environment: string = process.env.APP_ENV;\n",
            "console.log(\"hello, rsts!\");\n",
            "console.log(environment);\n",
        ),
    )
    .unwrap();

    // .gitignore — keep secrets out of version control; commit `.env.example`.
    fs::write(root.join(".gitignore"), "target/\n.env\n").unwrap();

    println!("  Created project `{name}`");
    println!();
    println!("  Get started:");
    println!("    cd {name}");
    println!("    rsts run");
}

// ── rsts fmt ─────────────────────────────────────────────────────────────────

/// `rsts fmt --default`: reset rsts-fmt.json to the default options, overwriting
/// the file.
fn cmd_fmt_default(dir: &Path) {
    let path = dir.join("rsts-fmt.json");
    let existed = path.exists();
    fs::write(&path, rsts_fmt::config::default_config_json()).unwrap_or_else(|e| {
        eprintln!("error: could not write rsts-fmt.json: {e}");
        process::exit(1);
    });
    println!(
        "  {} rsts-fmt.json with default options",
        if existed { "Reset" } else { "Created" }
    );
}

/// `rsts fmt --init`: add any missing options to rsts-fmt.json, keeping every
/// existing value. Creates the file with defaults when absent.
fn cmd_fmt_init(dir: &Path) {
    let path = dir.join("rsts-fmt.json");
    let existed = path.exists();
    let contents = match fs::read_to_string(&path) {
        Ok(existing) => rsts_fmt::config::merge_config_json(&existing).unwrap_or_else(|e| {
            eprintln!("error: {e}");
            process::exit(1);
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            rsts_fmt::config::default_config_json()
        }
        Err(error) => {
            eprintln!("error: could not read rsts-fmt.json: {error}");
            process::exit(1);
        }
    };
    fs::write(&path, contents).unwrap_or_else(|e| {
        eprintln!("error: could not write rsts-fmt.json: {e}");
        process::exit(1);
    });
    println!(
        "  {} rsts-fmt.json",
        if existed { "Updated" } else { "Created" }
    );
}

fn cmd_fmt(dir: &Path, files: &[&str], check: bool, stdout: bool) {
    if files.is_empty() {
        // Project-wide formatting (scan src/)
        let results = rsts_fmt::format_project(dir).unwrap_or_else(|e| {
            eprintln!("{e}");
            process::exit(1);
        });

        let mut changed = false;
        for (path, formatted) in &results {
            let original = std::fs::read_to_string(path).unwrap_or_default();
            if original != *formatted {
                if check {
                    println!("  Would format {path}");
                    changed = true;
                } else {
                    std::fs::write(path, formatted).unwrap();
                    println!("  Formatted {path}");
                }
            }
        }

        if check && changed {
            process::exit(1);
        }
    } else {
        // Specific files
        for file_path in files {
            let path = if Path::new(file_path).is_absolute() {
                PathBuf::from(file_path)
            } else {
                dir.join(file_path)
            };

            let original = std::fs::read_to_string(&path).unwrap_or_else(|e| {
                eprintln!("error: could not read `{file_path}`: {e}");
                process::exit(1);
            });

            let result = rsts_fmt::format_file(&path, Some(dir));
            let formatted = match result {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("{e}");
                    process::exit(1);
                }
            };

            if stdout {
                print!("{formatted}");
            } else if original != formatted {
                if check {
                    println!("  Would format {file_path}");
                    process::exit(1);
                } else {
                    std::fs::write(&path, &formatted).unwrap();
                    println!("  Formatted {file_path}");
                }
            }
        }
    }
}

// ── rsts lint ─────────────────────────────────────────────────────────────────

fn cmd_lint(dir: &Path, args: &[String]) {
    let explain_pos = args.iter().position(|a| a == "--explain");
    let init = args.iter().any(|a| a == "--init");
    let reset_default = args.iter().any(|a| a == "--default");
    let fix = args.iter().any(|a| a == "--fix");
    let format_json = args
        .windows(2)
        .any(|w| w[0] == "--format" && w[1] == "json");
    let max_warnings: Option<usize> = args
        .windows(2)
        .find(|w| w[0] == "--max-warnings")
        .and_then(|w| w[1].parse().ok());

    // --explain <rule>
    if let Some(pos) = explain_pos {
        let rule_name = args.get(pos + 1).map(|s| s.as_str()).unwrap_or("");
        let meta = rsts_lint::config::rule_meta(rule_name);
        match meta {
            Some(meta) => {
                println!("{} ({})", meta.name, meta.category.label());
                println!("  Default severity: {}", meta.default.label());
                println!("  Fixable: {}", if meta.fixable { "yes" } else { "no" });
                println!("  {}", meta.description);
            }
            None => {
                eprintln!("error: unknown lint rule `{rule_name}`");
                process::exit(1);
            }
        }
        return;
    }

    // --default: reset every rule to its default, overwriting the file.
    if reset_default {
        let path = dir.join("rsts-lint.json");
        let existed = path.exists();
        fs::write(&path, rsts_lint::config::default_config_json()).unwrap_or_else(|e| {
            eprintln!("error: could not write rsts-lint.json: {e}");
            process::exit(1);
        });
        println!(
            "  {} rsts-lint.json with default severities",
            if existed { "Reset" } else { "Created" }
        );
        return;
    }

    // --init: add any missing rules, keeping every existing rule's severity.
    if init {
        let path = dir.join("rsts-lint.json");
        let contents = match fs::read_to_string(&path) {
            Ok(existing) => rsts_lint::config::merge_config_json(&existing).unwrap_or_else(|e| {
                eprintln!("error: {e}");
                process::exit(1);
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                rsts_lint::config::default_config_json()
            }
            Err(error) => {
                eprintln!("error: could not read rsts-lint.json: {error}");
                process::exit(1);
            }
        };
        let existed = path.exists();
        fs::write(&path, contents).unwrap_or_else(|e| {
            eprintln!("error: could not write rsts-lint.json: {e}");
            process::exit(1);
        });
        println!(
            "  {} rsts-lint.json",
            if existed { "Updated" } else { "Created" }
        );
        return;
    }

    // Load config
    let config = rsts_lint::config::LintConfig::load(dir).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    // Determine explicit paths (skip flags and their values)
    let mut skip_next = false;
    let explicit: Vec<&str> = args
        .iter()
        .filter(|a| {
            if skip_next {
                skip_next = false;
                return false;
            }
            if *a == "--format" || *a == "--max-warnings" || *a == "--explain" {
                skip_next = true;
                return false;
            }
            !a.starts_with('-')
        })
        .map(|a| a.as_str())
        .collect();

    let reports = rsts_lint::lint_paths(dir, &explicit, &config).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    // --fix: apply safe fixes in-place, then re-lint for reporting
    if fix {
        for report in &reports {
            for diagnostic in &report.diagnostics {
                if let Some(lint_fix) = &diagnostic.fix {
                    let source = std::fs::read_to_string(&report.path).unwrap_or_default();
                    if lint_fix.range.end <= source.len() {
                        let mut bytes: Vec<u8> = source.bytes().collect();
                        bytes.splice(lint_fix.range.clone(), lint_fix.replacement.bytes());
                        std::fs::write(&report.path, bytes).unwrap_or_else(|e| {
                            eprintln!("error: could not write `{}`: {e}", report.path);
                        });
                        println!("  Fixed {} in {}", lint_fix.message, report.path);
                    }
                }
            }
        }
    }

    // Report diagnostics (re-lint after --fix to get clean results)
    let final_reports = if fix {
        rsts_lint::lint_paths(dir, &explicit, &config).unwrap_or_else(|e| {
            eprintln!("{e}");
            process::exit(1);
        })
    } else {
        reports
    };

    let mut has_errors = false;
    let mut warning_count = 0usize;

    // Read sources for rendering
    let sources: Vec<(String, String)> = final_reports
        .iter()
        .filter_map(|report| {
            let source = std::fs::read_to_string(&report.path).ok()?;
            Some((report.path.clone(), source))
        })
        .collect();

    if format_json {
        println!("{}", rsts_lint::render_json(&final_reports, &sources));
    } else {
        for report in &final_reports {
            let source = sources
                .iter()
                .find(|(path, _)| path == &report.path)
                .map(|(_, source)| source.as_str())
                .unwrap_or("");
            for diagnostic in &report.diagnostics {
                eprintln!(
                    "{}",
                    rsts_lint::render_pretty(&report.path, source, diagnostic)
                );
                eprintln!();
                match diagnostic.severity {
                    rsts_lint::Severity::Error => has_errors = true,
                    rsts_lint::Severity::Warn => warning_count += 1,
                    _ => {}
                }
            }
        }
    }

    if let Some(max) = max_warnings {
        if warning_count > max {
            has_errors = true;
        }
    }

    if has_errors {
        process::exit(1);
    }
}

// ── rsts build ────────────────────────────────────────────────────────────────

/// Compiles the project in `dir`. Returns the path to the produced binary.
fn cmd_build(dir: &Path, release: bool) -> PathBuf {
    // 1. Load project config
    let config = project::load_project(dir).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    let project_name = &config.project.name;
    let entry = dir.join(&config.build.entry);

    if !entry.exists() {
        eprintln!("error: entry point `{}` not found", config.build.entry);
        process::exit(1);
    }

    let optimized = release || config.build.optimize;
    let profile = if optimized { "release" } else { "debug" };
    println!(
        "  Compiling {} v{} ({profile})",
        project_name, config.project.version
    );

    // 2. Load and validate the env schema configured in rsts.json, keeping the
    //    `.env.example` mirror in sync with the readable env file.
    let env_schema = rsts_env::load_env_schema(dir, &config).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        process::exit(1);
    });
    let env_schema = match env_schema {
        Some((schema, diagnostics)) => {
            if let Err(e) = rsts_env::sync_env_example(&schema) {
                eprintln!(
                    "warning: could not write `{}`: {e}",
                    rsts_env::example_path(&schema.file_path).display()
                );
            }
            if !diagnostics.is_empty() {
                let rendered = diagnostics
                    .iter()
                    .map(|diagnostic| {
                        analysis::render_diagnostic(&schema.file_path, &schema.source, diagnostic)
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                eprintln!("{rendered}");
                process::exit(1);
            }
            Some(schema)
        }
        None => None,
    };

    // 3. Resolve, parse and bundle the entry point and all of its modules.
    let program = module_loader::load_program(&entry, env_schema.as_ref()).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    // 3. Codegen → LLVM IR
    let target_dir = dir.join("target");
    fs::create_dir_all(&target_dir).unwrap();

    let ll_stem = target_dir.join(project_name);
    let ll_path = format!("{}.ll", ll_stem.display());

    codegen::compile_with_env(
        &program,
        project_name,
        &ll_stem.to_string_lossy(),
        optimized,
        env_schema.as_ref(),
    )
    .unwrap_or_else(|e| {
        eprintln!("error[codegen]: {e}");
        process::exit(1);
    });

    // 6. clang: LLVM IR → native binary
    let binary_path = target_dir.join(project_name);

    let clang = find_clang();
    let mut clang_command = process::Command::new(&clang);
    clang_command.arg(&ll_path);
    if optimized {
        clang_command.args(["-O3", "-DNDEBUG"]);
    } else {
        clang_command.arg("-O0");
    }
    clang_command.arg("-lm");
    if let Some(runtime) = find_runtime_library() {
        clang_command.arg(runtime);
        clang_command.args(["-lpthread", "-ldl", "-lrt", "-lutil"]);
    }
    let binary_arg = binary_path.to_string_lossy().to_string();
    let status = clang_command
        .args(["-o", &binary_arg])
        .status()
        .unwrap_or_else(|_| {
            eprintln!("error: `{clang}` not found. Install LLVM 17 (sudo apt install clang-17).");
            process::exit(1);
        });

    if !status.success() {
        eprintln!("error: clang failed to compile the generated IR");
        process::exit(1);
    }

    println!("  Finished → {}", binary_path.display());
    binary_path
}

fn find_runtime_library() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("RSTS_RUNTIME_LIB").map(PathBuf::from) {
        if path.is_file() {
            return Some(path);
        }
    }
    let executable = std::env::current_exe().ok()?;
    let executable_dir = executable.parent()?;
    let candidates = [
        executable_dir.join("librsts_runtime.a"),
        executable_dir.join("../lib/rsts/librsts_runtime.a"),
    ];
    candidates.into_iter().find(|path| path.is_file())
}

// ── rsts run ──────────────────────────────────────────────────────────────────

fn cmd_run(binary: &Path) {
    let status = process::Command::new(binary).status().unwrap_or_else(|e| {
        eprintln!("error: could not run `{}`: {e}", binary.display());
        process::exit(1);
    });

    if !status.success() {
        process::exit(status.code().unwrap_or(1));
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Find an available clang binary (tries versioned names first).
fn find_clang() -> String {
    for candidate in &["clang-17", "clang-16", "clang-15", "clang"] {
        if process::Command::new(candidate)
            .arg("--version")
            .output()
            .is_ok()
        {
            return candidate.to_string();
        }
    }
    "clang".to_string()
}
