use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use rsts_codegen as codegen;
use rsts_core::borrow_checker::BorrowChecker;
use rsts_core::type_checker::{CheckSeverity, TypeChecker};
use rsts_core::{module_loader, project};
use rsts_fmt;

// ── CLI ───────────────────────────────────────────────────────────────────────

fn usage() -> ! {
    eprintln!(
        r#"rsts — TypeScript syntax, Rust semantics

Usage:
  rsts new <name>         Create a new rsts project
  rsts info               Show project metadata
   rsts build [--release]  Compile the project in the current directory
   rsts run [--release]    Compile and run the project
   rsts fmt [--check]      Format source files in the project
   rsts lsp                Start the Language Server over stdio
  rsts --version, -v      Print version
  rsts --help, -h         Print this help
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
        "dependencies": {}
    });

    fs::write(
        root.join("rsts.json"),
        serde_json::to_string_pretty(&config).unwrap() + "\n",
    )
    .unwrap();

    // rsts-fmt.json
    let fmt_config = serde_json::json!({
        "array_expand": "simple",
        "arrow_parens": "always",
        "blank_lines": "collapse",
        "blank_lines_around_blocks": true,
        "brace_spacing": true,
        "brace_style": "same-line",
        "final_newline": true,
        "indent_style": "spaces",
        "indent_width": 4,
        "line_width": 80,
        "object_expand": "simple",
        "quote_style": "double",
        "semicolons": "always",
        "trailing_comma": "es5"
    });

    fs::write(
        root.join("rsts-fmt.json"),
        serde_json::to_string_pretty(&fmt_config).unwrap() + "\n",
    )
    .unwrap();

    // src/main.rsts
    fs::write(
        root.join("src/main.rsts"),
        concat!(
            "// Welcome to rsts!\n",
            "// TypeScript syntax, Rust semantics.\n",
            "\n",
            "console.log(\"hello, rsts!\");\n",
        ),
    )
    .unwrap();

    // .gitignore
    fs::write(root.join(".gitignore"), "target/\n").unwrap();

    println!("  Created project `{name}`");
    println!();
    println!("  Get started:");
    println!("    cd {name}");
    println!("    rsts run");
}

// ── rsts fmt ─────────────────────────────────────────────────────────────────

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

    // 2. Resolve, parse and bundle the entry point and all of its modules.
    let program = module_loader::load_program(&entry).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    // 3. Semantic type checking
    let semantic_diagnostics = TypeChecker::new().check_program(&program);
    let semantic_errors = semantic_diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == CheckSeverity::Error)
        .count();
    for diagnostic in &semantic_diagnostics {
        eprintln!(
            "{}[{}]: {}",
            match diagnostic.severity {
                CheckSeverity::Error => "error",
                CheckSeverity::Warning => "warning",
            },
            diagnostic.code,
            diagnostic.message
        );
    }
    if semantic_errors > 0 {
        eprintln!();
        eprintln!("aborting due to {semantic_errors} semantic error(s)");
        process::exit(1);
    }

    // 4. Borrow check
    let mut checker = BorrowChecker::new();
    let errors = checker.check_program(&program);

    for warning in checker.warnings() {
        eprintln!("{warning}");
    }

    if !errors.is_empty() {
        for err in &errors {
            eprintln!("{err}");
        }
        eprintln!();
        eprintln!("aborting due to {} error(s)", errors.len());
        process::exit(1);
    }

    // 5. Codegen → LLVM IR
    let target_dir = dir.join("target");
    fs::create_dir_all(&target_dir).unwrap();

    let ll_stem = target_dir.join(project_name);
    let ll_path = format!("{}.ll", ll_stem.display());

    codegen::compile(
        &program,
        project_name,
        &ll_stem.to_string_lossy(),
        optimized,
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
