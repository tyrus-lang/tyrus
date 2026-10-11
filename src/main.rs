use std::env;
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process;

use tyrus_codegen as codegen;
use tyrus_core::{diagnostics, env as tyrus_env, module_loader, project};

#[path = "compile/compile.rs"]
mod compile;
mod db;
#[path = "mcp/mcp.rs"]
mod mcp;
#[path = "repl/repl.rs"]
mod repl;
#[path = "repl_transform/repl_transform.rs"]
mod repl_transform;
#[path = "sealed_env/sealed_env.rs"]
mod sealed_env;
#[path = "watch/watch.rs"]
mod watch;

fn usage() -> ! {
    eprintln!(
        r#"tyrus, TypeScript syntax, Rust semantics

Usage:
  tyrus new [name] [--target script|cli|api] [--database none|sqlite|postgresql|mysql|mongodb]
                           Create a new tyrus project (prompts for name/target when omitted)
  tyrus --init              Add missing default keys to tyrus.json (keeps existing values)
  tyrus info                Show project metadata
  tyrus db introspect       Create or refresh the SQLite schema snapshot
  tyrus db check            Compare the SQLite schema with its snapshot
  tyrus db diff             Show Model, snapshot, and database differences
  tyrus db explain-sql [SQL] Normalize SQL and show inferred parameter types
  tyrus db migrate create <name>  Create a numbered SQL migration file for the configured backend
  tyrus db migrate generate <name> Generate a SQLite or initial PostgreSQL/MySQL migration from @model declarations
  tyrus db migrate status         Show applied and pending SQLite migrations
  tyrus db migrate apply          Apply pending SQLite migrations atomically
  tyrus db seed status [name]     Show applied and pending Tyrus seeds
  tyrus db apply <name.tyr>       Run one Tyrus seed from db/seeds/
  tyrus mcp install               Configure MCP clients and download Tyrus documentation
  tyrus mcp update                Refresh MCP documentation and client configuration
  tyrus mcp status                Show MCP cache and configured clients
  tyrus mcp uninstall             Remove Tyrus MCP configuration and cache
  tyrus mcp serve                 Run the MCP server over stdio (started by clients)
  tyrus build [--release] [--rotate-seal-key] [--sandbox] [--compile-target native|wasm]
               [--pgo-generate | --pgo-use]
                            Compile the project in the current directory
                            --sandbox skips env loading (for playground use)
                            --pgo-generate builds an instrumented binary that writes a profile
                            --pgo-use builds against the merged profile (needs --release)
   tyrus pgo-merge           Merge the profiles an instrumented run wrote into one file
   tyrus check               Type-check and borrow-check the project without generating code
   tyrus test [<path>]       Run every `*.test.tyr` file in the project and report pass/fail
                           <path> runs one test file, or every test file under a directory
   tyrus run [<path>] [--release] [--rotate-seal-key] [-- <args>...]
                           Compile and run `src/main.tyr`, or the specified file
                           arguments after `--` are passed to the program
   tyrus watch [--run | --test | --command <cmd>] [--debounce <ms>] [--clear]
                           Rebuild whenever a `.tyr` file or tyrus.json changes
                           --run starts the program after each successful build
                           --test runs the tests; --command runs a shell command instead
  tyrus dev [--debounce <ms>] [--clear]
                           Rebuild and restart the project after every source change
   tyrus fmt [--check] [--stdout] [--init] [--default] [<path>...]
                           Format source files in the project
                           --init adds any missing options to tyrus-fmt.json (keeps existing)
                           --default resets tyrus-fmt.json to default options
   tyrus lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]
                           Lint source files in the project
                           --init adds any missing rules to tyrus-lint.json (keeps existing)
                           --default resets tyrus-lint.json to default severities
   tyrus explain <error-code>
                           Explain a public compiler diagnostic code such as E0308
    tyrus repl                 Start an interactive REPL session
   tyrus lsp                 Start the Language Server over stdio
  tyrus --version, -v       Print version
  tyrus --help, -h          Print this help
"#
    );
    process::exit(0);
}

fn main() {
    let args: Vec<String> = env::args().collect();

    match args.get(1).map(std::string::String::as_str) {
        Some("new") => {
            let target_arg = args
                .windows(2)
                .find(|w| w[0] == "--target")
                .map(|w| w[1].clone());
            let database_arg = args
                .windows(2)
                .find(|w| w[0] == "--database")
                .map(|w| w[1].clone());
            let name_arg = args.iter().enumerate().skip(2).find_map(|(index, arg)| {
                if arg.starts_with('-')
                    || index > 2 && matches!(args[index - 1].as_str(), "--target" | "--database")
                {
                    None
                } else {
                    Some(arg.clone())
                }
            });
            cmd_new(
                name_arg.as_deref(),
                target_arg.as_deref(),
                database_arg.as_deref(),
            );
        }
        Some("build") => {
            let dir = env::current_dir().unwrap();
            let compile_target = parse_compile_target(&args[2..]);
            let sandbox = args.iter().any(|arg| arg == "--sandbox");
            let release = args.iter().any(|arg| arg == "--release");
            let pgo = parse_pgo_mode(&args[2..], release);
            cmd_build(
                &dir,
                release,
                args.iter().any(|arg| arg == "--rotate-seal-key"),
                false,
                None,
                compile_target,
                sandbox,
                pgo,
            );
        }
        Some("pgo-merge") => {
            let dir = env::current_dir().unwrap();
            match compile::merge_pgo_profiles(&dir.join("target")) {
                Ok(path) => println!("  Merged profile → {}", path.display()),
                Err(message) => {
                    eprintln!("{message}");
                    process::exit(1);
                }
            }
        }
        Some("check") => {
            let dir = env::current_dir().unwrap();
            cmd_check(&dir);
        }
        Some("test") => {
            let dir = env::current_dir().unwrap();
            cmd_test(&dir, &args[2..]);
        }
        Some("db") => {
            let dir = env::current_dir().unwrap();
            db::run(&dir, &args[2..]);
        }
        Some("mcp") => mcp::run(&args[2..]),
        Some("info") => {
            let dir = env::current_dir().unwrap();
            cmd_info(&dir);
        }
        Some("--init") => {
            let dir = env::current_dir().unwrap();
            cmd_init(&dir);
        }
        Some("run") => {
            let dir = env::current_dir().unwrap();
            let compile_target = parse_compile_target(&args[2..]);
            let (entry, release, rotate_seal_key, forwarded) = parse_run_args(&args[2..])
                .unwrap_or_else(|error| {
                    eprintln!("error: {error}\nRun `tyrus --help` for usage.");
                    process::exit(1);
                });
            let binary = cmd_build(
                &dir,
                release,
                rotate_seal_key,
                false,
                entry.as_deref(),
                compile_target,
                false,
                compile::PgoMode::Off,
            );
            cmd_run(&binary, &forwarded);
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
                    .map(std::string::String::as_str)
                    .collect();
                cmd_fmt(&dir, &files, check, stdout);
            }
        }
        Some("lint") => {
            let dir = env::current_dir().unwrap();
            let args: Vec<String> = args.iter().skip(2).cloned().collect();
            cmd_lint(&dir, &args);
        }
        Some("watch") => {
            let dir = env::current_dir().unwrap();
            let options = watch::parse_watch_args(&args[2..]).unwrap_or_else(|error| {
                eprintln!("error: {error}\nRun `tyrus --help` for usage.");
                process::exit(1);
            });
            watch::run(&dir, options);
        }
        Some("dev") => {
            let dir = env::current_dir().unwrap();
            let options = watch::parse_dev_args(&args[2..]).unwrap_or_else(|error| {
                eprintln!("error: {error}\nRun `tyrus --help` for usage.");
                process::exit(1);
            });
            watch::run(&dir, options);
        }
        Some("explain") => cmd_explain(args.get(2).map(String::as_str)),
        Some("repl") => repl::run(),
        Some("lsp") => tyrus_lsp::run(),
        Some("--version" | "-v") => {
            println!("tyrus 0.1.0");
        }
        Some("--help" | "-h") | None => usage(),
        Some(other) => {
            eprintln!("error: unknown command `{other}`\nRun `tyrus --help` for usage.");
            process::exit(1);
        }
    }
}

fn cmd_explain(argument: Option<&str>) {
    let Some(code) = argument else {
        eprintln!("error: missing error code\nUsage: tyrus explain <error-code>");
        process::exit(1);
    };
    let Some(diagnostic) = diagnostics::find(code) else {
        eprintln!("error: unknown public compiler diagnostic `{code}`");
        process::exit(1);
    };

    println!("{}: {}", diagnostic.code, diagnostic.title);
    println!("  Category: {}", diagnostic.category.label());
    println!(
        "  Documentation: https://tyruslang.org/language/errors#{}",
        diagnostic.documentation_anchor
    );
}

fn cmd_info(dir: &Path) {
    let config = project::load_project(dir).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });
    let project = config.project;
    let authors = if project.authors.is_empty() {
        "-".to_string()
    } else {
        project.authors.join(", ")
    };
    let description = if project.description.is_empty() {
        "-"
    } else {
        &project.description
    };

    println!("Name: {}", project.name);
    println!("Version: {}", project.version);
    println!("Description: {description}");
    println!("Authors: {authors}");
}

fn cmd_init(dir: &Path) {
    let path = dir.join("tyrus.json");
    let existed = path.exists();
    let project_name = dir
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("tyrus-app");
    let contents = match fs::read_to_string(&path) {
        Ok(existing) => {
            project::merge_project_config_json(&existing, project_name).unwrap_or_else(|error| {
                eprintln!("error: {error}");
                process::exit(1);
            })
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            project::default_project_config_json(project_name)
        }
        Err(error) => {
            eprintln!("error: could not read tyrus.json: {error}");
            process::exit(1);
        }
    };
    fs::write(&path, contents).unwrap_or_else(|error| {
        eprintln!("error: could not write tyrus.json: {error}");
        process::exit(1);
    });
    println!(
        "  {} tyrus.json",
        if existed { "Updated" } else { "Created" }
    );
}

fn parse_compile_target(args: &[String]) -> codegen::CompileTarget {
    let value = args
        .windows(2)
        .find(|w| w[0] == "--compile-target")
        .map(|w| w[1].as_str());
    match value {
        Some("wasm") => codegen::CompileTarget::Wasm,
        Some(other) => {
            eprintln!("error: unknown compile target `{other}` (expected `native` or `wasm`)");
            process::exit(1);
        }
        None => codegen::CompileTarget::Native,
    }
}

#[derive(Clone, Copy)]
enum Target {
    Script,
    Cli,
    Api,
}

#[derive(Clone, Copy)]
enum NewDatabase {
    None,
    Sqlite,
    Postgresql,
    Mysql,
    Mongodb,
}

impl NewDatabase {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "none" => Some(Self::None),
            "sqlite" => Some(Self::Sqlite),
            "postgresql" => Some(Self::Postgresql),
            "mysql" => Some(Self::Mysql),
            "mongodb" => Some(Self::Mongodb),
            _ => None,
        }
    }

    fn connection_backend(self) -> Option<&'static str> {
        match self {
            Self::Postgresql => Some("postgresql"),
            Self::Mysql => Some("mysql"),
            Self::Mongodb => Some("mongodb"),
            Self::None | Self::Sqlite => None,
        }
    }

    fn project_config(self) -> Option<serde_json::Value> {
        match self {
            Self::None => None,
            Self::Sqlite => Some(serde_json::json!({
                "backend": "sqlite",
                "path": "./data/app.db",
                "sqlite": {
                    "journalMode": "wal",
                    "synchronous": "full",
                    "busyTimeoutMs": 5000
                }
            })),
            Self::Postgresql | Self::Mysql | Self::Mongodb => Some(serde_json::json!({
                "backend": self.connection_backend().unwrap(),
                "connectionEnv": "DATABASE_URL"
            })),
        }
    }
}

impl Target {
    fn as_str(self) -> &'static str {
        match self {
            Target::Script => "script",
            Target::Cli => "cli",
            Target::Api => "api",
        }
    }

    fn parse(value: &str) -> Option<Target> {
        match value {
            "script" => Some(Target::Script),
            "cli" => Some(Target::Cli),
            "api" => Some(Target::Api),
            _ => None,
        }
    }
}

fn validate_project_name(name: &str) -> Result<(), &'static str> {
    let name = name.trim();
    if name.is_empty() {
        return Err("the project name cannot be empty");
    }
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        return Err("the project name cannot start with a digit");
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("the project name may only contain letters, digits, `-` and `_`");
    }
    Ok(())
}

fn resolve_project_name(name_arg: Option<&str>) -> String {
    if let Some(name) = name_arg {
        if let Err(reason) = validate_project_name(name) {
            eprintln!("error: {reason}");
            process::exit(1);
        }
        return name.to_string();
    }
    if !std::io::stdin().is_terminal() {
        eprintln!(
            "error: missing project name\nUsage: tyrus new <name> [--target script|cli|api] [--database none|sqlite|postgresql|mysql|mongodb]"
        );
        process::exit(1);
    }
    inquire::Text::new("Project name?")
        .with_validator(|input: &str| match validate_project_name(input) {
            Ok(()) => Ok(inquire::validator::Validation::Valid),
            Err(reason) => Ok(inquire::validator::Validation::Invalid(reason.into())),
        })
        .prompt()
        .unwrap_or_else(|_| {
            eprintln!("error: project creation cancelled");
            process::exit(1);
        })
}

fn resolve_target(target_arg: Option<&str>) -> Target {
    if let Some(target) = target_arg {
        return Target::parse(target).unwrap_or_else(|| {
            eprintln!("error: unknown target `{target}` (expected script, cli or api)");
            process::exit(1);
        });
    }
    if !std::io::stdin().is_terminal() {
        return Target::Script;
    }
    let choice = inquire::Select::new("Target?", vec!["script", "cli", "api"])
        .with_starting_cursor(1)
        .with_help_message(
            "script: a plain program · cli: interactive prompts · api: an HTTP server",
        )
        .prompt()
        .unwrap_or_else(|_| {
            eprintln!("error: project creation cancelled");
            process::exit(1);
        });
    Target::parse(choice).unwrap_or(Target::Script)
}

fn resolve_new_database(target: Target, database_arg: Option<&str>) -> NewDatabase {
    if let Some(value) = database_arg {
        return NewDatabase::parse(value).unwrap_or_else(|| {
            eprintln!("error: unknown database `{value}` (expected none, sqlite, postgresql, mysql or mongodb)");
            process::exit(1);
        });
    }
    if !matches!(target, Target::Api) || !std::io::stdin().is_terminal() {
        return NewDatabase::None;
    }
    match inquire::Select::new(
        "Database?",
        vec!["none", "sqlite", "postgresql", "mysql", "mongodb"],
    )
    .with_starting_cursor(0)
    .with_help_message("Choose a backend now, or add database configuration later.")
    .prompt()
    {
        Ok(value) => NewDatabase::parse(value).unwrap_or(NewDatabase::None),
        Err(_) => {
            eprintln!("error: project creation cancelled");
            process::exit(1);
        }
    }
}

fn cmd_new(name_arg: Option<&str>, target_arg: Option<&str>, database_arg: Option<&str>) {
    let name = resolve_project_name(name_arg);
    let name = name.trim();
    let target = resolve_target(target_arg);
    let database = resolve_new_database(target, database_arg);
    let root = Path::new(name);

    if root.exists() {
        eprintln!("error: directory `{name}` already exists");
        process::exit(1);
    }

    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("target")).unwrap();

    let project_config = project::project_config_json_with_database(
        name,
        Some(target.as_str()),
        database.project_config(),
    );
    fs::write(root.join("tyrus.json"), project_config).unwrap();
    if matches!(database, NewDatabase::Sqlite) {
        fs::create_dir_all(root.join("data")).unwrap();
    }

    let mut env = concat!(
        "# Every variable needs a `@type` and a value. Decorators may be raw\n",
        "# (`@type(u32)`) or commented (`# @type(u32)`); use the commented form\n",
        "# when the .env is also consumed by another loader, e.g. Docker.\n",
        "@type(string)\n",
        "@in([\"development\", \"production\", \"test\", \"staging\"])\n",
        "TYRUS_ENV=development\n",
    )
    .to_string();
    if database.connection_backend().is_some() {
        env.push_str("\n@type(string)\nDATABASE_URL=\n");
    }
    fs::write(root.join(".env"), &env).unwrap();
    fs::write(
        root.join(".env.example"),
        tyrus_env::render_env_example(&env),
    )
    .unwrap();

    fs::write(
        root.join("tyrus-fmt.json"),
        tyrus_fmt::config::default_config_json(),
    )
    .unwrap();

    fs::write(
        root.join("tyrus-lint.json"),
        match target {
            Target::Api => api_lint_config_json(),
            Target::Script | Target::Cli => tyrus_lint::config::default_config_json(),
        },
    )
    .unwrap();

    write_target_sources(root, target);
    write_test_scaffold(root, target);

    fs::write(
        root.join(".gitignore"),
        "target/\n.env\n.env.*\n!.env*.example\n",
    )
    .unwrap();

    println!("  Created project `{name}` ({} target)", target.as_str());
    println!();
    println!("  Get started:");
    println!("    cd {name}");
    println!("    tyrus run");
    println!("    tyrus test");
}

fn write_test_scaffold(root: &Path, target: Target) {
    fs::create_dir_all(root.join("__tests__")).unwrap();
    let header = concat!(
        "// Any file named `*.test.tyr` is a test, wherever it is in the\n",
        "// project, and `tyrus test` runs it. `__tests__/` is the conventional\n",
        "// folder; a test may also sit next to the code it covers.\n",
    );
    let body = match target {
        Target::Script => concat!(
            "import { describe, it, expect } from \"tyrus:test\";\n",
            "import { greeting } from \"#/greeting\";\n",
            "\n",
            "describe(\"greeting\", () => {\n",
            "    it(\"greets by name\", () => {\n",
            "        expect(greeting(\"tyrus\")).toBe(\"hello, tyrus!\");\n",
            "    });\n",
            "});\n",
        ),
        Target::Cli | Target::Api => concat!(
            "import { describe, it, expect } from \"tyrus:test\";\n",
            "\n",
            "const total = (prices: i32[]): i32 => {\n",
            "    let sum: i32 = 0;\n",
            "    for (const price of prices) {\n",
            "        sum += price;\n",
            "    }\n",
            "    return sum;\n",
            "};\n",
            "\n",
            "describe(\"total\", () => {\n",
            "    it(\"adds the prices\", () => {\n",
            "        expect(total([10, 20, 12])).toBe(42);\n",
            "    });\n",
            "});\n",
        ),
    };
    let name = match target {
        Target::Script => "__tests__/greeting.test.tyr",
        Target::Cli | Target::Api => "__tests__/example.test.tyr",
    };
    fs::write(root.join(name), format!("{header}{body}")).unwrap();
}

fn write_target_sources(root: &Path, target: Target) {
    match target {
        Target::Script => {
            fs::write(
                root.join("src/greeting.tyr"),
                concat!(
                    "// A module of its own, so `__tests__/greeting.test.tyr` has\n",
                    "// something to import and check.\n",
                    "\n",
                    "export const greeting = (name: string): string => {\n",
                    "    return `hello, ${name}!`;\n",
                    "};\n",
                ),
            )
            .unwrap();
            fs::write(
                root.join("src/main.tyr"),
                concat!(
                    "// Welcome to tyrus!\n",
                    "// TypeScript syntax, Rust semantics.\n",
                    "\n",
                    "import { greeting } from \"#/greeting\";\n",
                    "\n",
                    "const main = (): void => {\n",
                    "    const environment: string = process.env.TYRUS_ENV;\n",
                    "    console.log(greeting(\"tyrus\"));\n",
                    "    console.log(environment);\n",
                    "};\n",
                ),
            )
            .unwrap();
        }
        Target::Cli => {
            fs::create_dir_all(root.join("src/prompts")).unwrap();
            fs::write(
                root.join("src/prompts/setup.tyr"),
                concat!(
                    "import { input, select, multiselect, confirm, integer } from \"tyrus:cli\";\n",
                    "\n",
                    "// Interactive setup flow. Each prompt takes an options object;\n",
                    "// the prompt UI renders on stderr, so stdout stays clean.\n",
                    "export const runSetup = (): void => {\n",
                    "    const name: string = input({\n",
                    "        message: \"Project name?\",\n",
                    "        default: \"my-app\",\n",
                    "        minLength: 1,\n",
                    "    });\n",
                    "    const target: string = select({\n",
                    "        message: \"Which target?\",\n",
                    "        choices: [\"script\", \"cli\", \"api\"],\n",
                    "        default: \"cli\",\n",
                    "    });\n",
                    "    const features: string[] = multiselect({\n",
                    "        message: \"Enable which features?\",\n",
                    "        choices: [\"tyrus-lint\", \"tests\", \"ci\"],\n",
                    "        required: true,\n",
                    "    });\n",
                    "    const port: i64 = integer({\n",
                    "        message: \"Port?\",\n",
                    "        default: 3000,\n",
                    "        min: 1,\n",
                    "        max: 65535,\n",
                    "    });\n",
                    "    const git: boolean = confirm({\n",
                    "        message: \"Initialize a git repository?\",\n",
                    "        default: true,\n",
                    "    });\n",
                    "    console.log(\"name:\");\n",
                    "    console.log(name);\n",
                    "    console.log(\"target:\");\n",
                    "    console.log(target);\n",
                    "    console.log(\"features:\");\n",
                    "    console.log(features);\n",
                    "    console.log(\"port:\");\n",
                    "    console.log(port);\n",
                    "    console.log(\"git:\");\n",
                    "    console.log(git);\n",
                    "};\n",
                ),
            )
            .unwrap();
            fs::write(
                root.join("src/main.tyr"),
                concat!(
                    "import { runSetup } from \"./prompts/setup\";\n",
                    "\n",
                    "const main = (): void => {\n",
                    "    runSetup();\n",
                    "};\n",
                ),
            )
            .unwrap();
        }
        Target::Api => {
            fs::create_dir_all(root.join("src/routes")).unwrap();
            fs::create_dir_all(root.join("src/controllers")).unwrap();
            fs::create_dir_all(root.join("src/services")).unwrap();
            fs::create_dir_all(root.join("src/repositories")).unwrap();
            fs::create_dir_all(root.join("src/models")).unwrap();
            fs::create_dir_all(root.join("src/schemas")).unwrap();
            fs::write(
                root.join("src/main.tyr"),
                concat!(
                    "import { createRouter, HttpError, HttpRouter } from \"tyrus:http\";\n",
                    "\n",
                    "const main = (): void => {\n",
                    "    const app: HttpRouter = createRouter();\n",
                    "    try {\n",
                    "        app.listen(3000);\n",
                    "    } catch (error: HttpError) {\n",
                    "        console.error(`${error.code}: ${error.message}`);\n",
                    "    }\n",
                    "};\n",
                ),
            )
            .unwrap();
            fs::write(
                root.join("src/routes/user.tyr"),
                concat!(
                    "import { HttpRouter } from \"tyrus:http\";\n",
                    "import { createUserController, getUserController } from \"../controllers/user\";\n",
                    "import { CreateUserBody, CreateUserRequest, GetUserRequest, UserParams, UserResponse } from \"../schemas/user\";\n",
                    "\n",
                    "export default (router: HttpRouter): void => {\n",
                    "    router.get(\"/users/:id\", {\n",
                    "        params: UserParams,\n",
                    "        response: { 200: UserResponse },\n",
                    "        handler: getUserController,\n",
                    "    });\n",
                    "\n",
                    "    router.post(\"/users\", {\n",
                    "        body: CreateUserBody,\n",
                    "        response: { 201: UserResponse },\n",
                    "        handler: createUserController,\n",
                    "    });\n",
                    "};\n",
                ),
            )
            .unwrap();
            fs::write(
                root.join("src/controllers/user.tyr"),
                concat!(
                    "import { HttpReply, HttpStatus } from \"tyrus:http\";\n",
                    "import { createUserService, getUserService } from \"../services/user\";\n",
                    "import { CreateUserBody, CreateUserRequest, GetUserRequest, UserParams, UserResponse } from \"../schemas/user\";\n",
                    "\n",
                    "export function getUserController(request: GetUserRequest, reply: HttpReply<UserResponse>): void {\n",
                    "    const user: UserResponse = getUserService(request.params.id);\n",
                    "    reply.status(HttpStatus.Ok).send(user);\n",
                    "}\n",
                    "\n",
                    "export function createUserController(request: CreateUserRequest, reply: HttpReply<UserResponse>): void {\n",
                    "    const user: UserResponse = createUserService(request.body);\n",
                    "    reply.status(HttpStatus.Created).send(user);\n",
                    "}\n",
                ),
            )
            .unwrap();
            fs::write(
                root.join("src/services/user.tyr"),
                concat!(
                    "import { User } from \"../models/user\";\n",
                    "import { createUserRepository, findUserByIdRepository } from \"../repositories/user\";\n",
                    "import { CreateUserBody, UserResponse } from \"../schemas/user\";\n",
                    "\n",
                    "export const getUserService = (id: string): UserResponse => {\n",
                    "    const user: User = findUserByIdRepository(id);\n",
                    "    return { id: user.id, name: user.name };\n",
                    "};\n",
                    "\n",
                    "export const createUserService = (body: CreateUserBody): UserResponse => {\n",
                    "    const user: User = createUserRepository(body);\n",
                    "    return { id: user.id, name: user.name };\n",
                    "};\n",
                ),
            )
            .unwrap();
            fs::write(
                root.join("src/repositories/user.tyr"),
                concat!(
                    "import { User } from \"../models/user\";\n",
                    "import { CreateUserBody } from \"../schemas/user\";\n",
                    "\n",
                    "export const findUserByIdRepository = (id: string): User => {\n",
                    "    return { id: id, name: \"Ada Lovelace\" };\n",
                    "};\n",
                    "\n",
                    "export const createUserRepository = (body: CreateUserBody): User => {\n",
                    "    return { id: \"user-1\", name: body.name };\n",
                    "};\n",
                ),
            )
            .unwrap();
            fs::write(
                root.join("src/models/user.tyr"),
                concat!(
                    "export interface User {\n",
                    "    id: string;\n",
                    "    name: string;\n",
                    "}\n",
                ),
            )
            .unwrap();
            fs::write(
                root.join("src/schemas/user.tyr"),
                concat!(
                    "export interface UserParams {\n",
                    "    id: string;\n",
                    "}\n",
                    "\n",
                    "export interface GetUserRequest {\n",
                    "    readonly params: UserParams;\n",
                    "}\n",
                    "\n",
                    "export interface CreateUserBody {\n",
                    "    @minLength(1)\n",
                    "    name: string;\n",
                    "}\n",
                    "\n",
                    "export interface CreateUserRequest {\n",
                    "    readonly body: CreateUserBody;\n",
                    "}\n",
                    "\n",
                    "export interface UserResponse {\n",
                    "    id: string;\n",
                    "    name: string;\n",
                    "}\n",
                ),
            )
            .unwrap();
        }
    }
}

fn api_lint_config_json() -> String {
    concat!(
        "{\n",
        "    \"api-no-verb-in-path\": \"warn\",\n",
        "    \"api-prefer-resource-nouns\": \"warn\",\n",
        "    \"controller-must-send-response\": \"error\",\n",
        "    \"controller-no-db-access\": \"error\",\n",
        "    \"controller-no-try-catch\": \"warn\",\n",
        "    \"http-no-raw-status-code\": \"warn\",\n",
        "    \"no-layer-skip\": \"warn\",\n",
        "    \"no-upward-imports\": \"error\",\n",
        "    \"repository-no-http-error\": \"warn\",\n",
        "    \"repository-only-db-access\": \"error\",\n",
        "    \"route-no-business-logic\": \"warn\",\n",
        "    \"service-no-reply\": \"error\"\n",
        "}\n",
    )
    .to_string()
}

fn cmd_fmt_default(dir: &Path) {
    let path = dir.join("tyrus-fmt.json");
    let existed = path.exists();
    fs::write(&path, tyrus_fmt::config::default_config_json()).unwrap_or_else(|e| {
        eprintln!("error: could not write tyrus-fmt.json: {e}");
        process::exit(1);
    });
    println!(
        "  {} tyrus-fmt.json with default options",
        if existed { "Reset" } else { "Created" }
    );
}

fn cmd_fmt_init(dir: &Path) {
    let path = dir.join("tyrus-fmt.json");
    let existed = path.exists();
    let contents = match fs::read_to_string(&path) {
        Ok(existing) => tyrus_fmt::config::merge_config_json(&existing).unwrap_or_else(|e| {
            eprintln!("error: {e}");
            process::exit(1);
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            tyrus_fmt::config::default_config_json()
        }
        Err(error) => {
            eprintln!("error: could not read tyrus-fmt.json: {error}");
            process::exit(1);
        }
    };
    fs::write(&path, contents).unwrap_or_else(|e| {
        eprintln!("error: could not write tyrus-fmt.json: {e}");
        process::exit(1);
    });
    println!(
        "  {} tyrus-fmt.json",
        if existed { "Updated" } else { "Created" }
    );
}

fn cmd_fmt(dir: &Path, files: &[&str], check: bool, stdout: bool) {
    if files.is_empty() {
        let results = tyrus_fmt::format_project(dir).unwrap_or_else(|e| {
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

            let result = tyrus_fmt::format_file(&path, Some(dir));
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

    if let Some(pos) = explain_pos {
        let rule_name = args.get(pos + 1).map_or("", std::string::String::as_str);
        let meta = tyrus_lint::config::rule_meta(rule_name);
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

    if reset_default {
        let path = dir.join("tyrus-lint.json");
        let existed = path.exists();
        fs::write(&path, tyrus_lint::config::default_config_json()).unwrap_or_else(|e| {
            eprintln!("error: could not write tyrus-lint.json: {e}");
            process::exit(1);
        });
        println!(
            "  {} tyrus-lint.json with default severities",
            if existed { "Reset" } else { "Created" }
        );
        return;
    }

    if init {
        let path = dir.join("tyrus-lint.json");
        let contents = match fs::read_to_string(&path) {
            Ok(existing) => tyrus_lint::config::merge_config_json(&existing).unwrap_or_else(|e| {
                eprintln!("error: {e}");
                process::exit(1);
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                tyrus_lint::config::default_config_json()
            }
            Err(error) => {
                eprintln!("error: could not read tyrus-lint.json: {error}");
                process::exit(1);
            }
        };
        let existed = path.exists();
        fs::write(&path, contents).unwrap_or_else(|e| {
            eprintln!("error: could not write tyrus-lint.json: {e}");
            process::exit(1);
        });
        println!(
            "  {} tyrus-lint.json",
            if existed { "Updated" } else { "Created" }
        );
        return;
    }

    let config = tyrus_lint::config::LintConfig::load(dir).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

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
        .map(std::string::String::as_str)
        .collect();

    let reports = tyrus_lint::lint_paths(dir, &explicit, &config).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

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

    let final_reports = if fix {
        tyrus_lint::lint_paths(dir, &explicit, &config).unwrap_or_else(|e| {
            eprintln!("{e}");
            process::exit(1);
        })
    } else {
        reports
    };

    let mut has_errors = false;
    let mut warning_count = 0usize;

    let sources: Vec<(String, String)> = final_reports
        .iter()
        .filter_map(|report| {
            let source = std::fs::read_to_string(&report.path).ok()?;
            Some((report.path.clone(), source))
        })
        .collect();

    if format_json {
        println!("{}", tyrus_lint::render_json(&final_reports, &sources));
    } else {
        for report in &final_reports {
            let source = sources
                .iter()
                .find(|(path, _)| path == &report.path)
                .map_or("", |(_, source)| source.as_str());
            for diagnostic in &report.diagnostics {
                eprintln!(
                    "{}",
                    tyrus_lint::render_pretty(&report.path, source, diagnostic)
                );
                eprintln!();
                match diagnostic.severity {
                    tyrus_lint::Severity::Error => has_errors = true,
                    tyrus_lint::Severity::Warn => warning_count += 1,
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

fn cmd_check(dir: &Path) {
    let config = project::load_project(dir).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });
    let entry = dir.join("src/main.tyr");
    if !entry.exists() {
        eprintln!("error: required entry file `src/main.tyr` not found");
        process::exit(1);
    }
    println!(
        "  Checking {} v{}",
        config.project.name, config.project.version
    );

    let env_schema = tyrus_env::load_env_schema(dir, &config).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        process::exit(1);
    });
    let env_schema = match env_schema {
        Some((schema, diagnostics)) => {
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
    };

    module_loader::load_program(&entry, env_schema.as_ref()).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    println!("  Finished, no errors");
}

fn parse_pgo_mode(args: &[String], release: bool) -> compile::PgoMode {
    match pgo_mode_from(args, release) {
        Ok(mode) => mode,
        Err(message) => {
            eprintln!("{message}");
            process::exit(1);
        }
    }
}

fn pgo_mode_from(args: &[String], release: bool) -> Result<compile::PgoMode, String> {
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
fn cmd_build(
    dir: &Path,
    release: bool,
    rotate_seal_key: bool,
    test_mode: bool,
    entry_path: Option<&Path>,
    compile_target: codegen::CompileTarget,
    sandbox: bool,
    pgo: compile::PgoMode,
) -> PathBuf {
    let config = project::load_project(dir).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    let project_name = &config.project.name;
    let entry = entry_path.map_or_else(|| dir.join("src/main.tyr"), |path| dir.join(path));

    if !entry.exists() {
        eprintln!("error: entry file `{}` not found", entry.display());
        process::exit(1);
    }

    let optimized = release || config.build.optimize;
    let profile = if optimized { "release" } else { "debug" };
    println!(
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
        let sealed =
            sealed_env::prepare(project_name, &schema.source, &target_dir, rotate_seal_key)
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
    // writes `target/<project>`, while a test file compiles below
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
        (target_dir.clone(), project_name.clone())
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

    let binary_path = artifact_dir.join(&artifact_stem);

    match compile_target {
        codegen::CompileTarget::Native => {
            let clang = find_clang();
            let mut clang_command = process::Command::new(&clang);
            clang_command.arg(&ll_path);
            if optimized {
                clang_command.args(["-O3", "-DNDEBUG"]);
                compile::configure_release_debug_stripping(&mut clang_command);
                compile::configure_release_link_time_optimization(&mut clang_command);
            } else {
                clang_command.arg("-O0");
            }
            clang_command.arg("-lm");
            if let Some(runtime) = find_runtime_library(
                optimized,
                optimized && compile::release_link_time_optimization_is_available(),
            ) {
                clang_command.arg(runtime);
                clang_command.args(["-lpthread", "-ldl", "-lrt", "-lutil"]);
            }
            compile::configure_sanitizer_linking(&mut clang_command);
            compile::configure_dead_code_stripping(&mut clang_command);
            if let Err(message) = compile::configure_pgo(&mut clang_command, pgo, &target_dir) {
                eprintln!("{message}");
                process::exit(1);
            }
            let binary_arg = binary_path.to_string_lossy().to_string();
            let status = clang_command
                .args(["-o", &binary_arg])
                .status()
                .unwrap_or_else(|_| {
                    eprintln!(
                        "error: `{clang}` not found. Install LLVM 22 (sudo apt install clang-22)."
                    );
                    process::exit(1);
                });

            if !status.success() {
                eprintln!("error: clang failed to compile the generated IR");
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
            let status = llc_command.status().unwrap_or_else(|_| {
                eprintln!("error: `{llc}` not found. Install LLVM 22 (sudo apt install llvm-22).");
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
            let status = ld_command.status().unwrap_or_else(|_| {
                eprintln!(
                    "error: `{wasm_ld}` not found. Install LLVM 22 (sudo apt install lld-22)."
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

    println!("  Finished → {}", binary_path.display());
    binary_path
}

fn parse_run_args(args: &[String]) -> Result<(Option<PathBuf>, bool, bool, Vec<String>), String> {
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
/// An installed compiler has separate native-object and LTO staticlibs. Debug
/// builds use the native archive because the system linker may not understand
/// LLVM bitcode. Release builds prefer the LTO archive only when a compatible
/// `ld.lld` is available. In a development checkout, the compiler is usually
/// `target/debug/tyrus`, so a release build instead prefers the native archive
/// from the sibling `target/release` profile.
///
/// Measured on a loop of 300 000 awaited async calls: 4,63 s against 0,40 s,
/// **11,6×**, from that one difference. Every benchmark run out of a
/// development checkout was measuring the debug runtime.
fn find_runtime_library(optimized: bool, use_lto_runtime: bool) -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("TYRUS_RUNTIME_LIB").map(PathBuf::from) {
        if path.is_file() {
            return Some(path);
        }
    }
    let executable = std::env::current_exe().ok()?;
    let executable_dir = executable.parent()?;
    let candidates = runtime_library_candidates(executable_dir, optimized, use_lto_runtime);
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

fn runtime_library_candidates(
    executable_dir: &Path,
    optimized: bool,
    use_lto_runtime: bool,
) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if use_lto_runtime {
        candidates.push(executable_dir.join("libtyrus_runtime_lto.a"));
        candidates.push(executable_dir.join("../lib/tyrus/libtyrus_runtime_lto.a"));
    }
    if optimized {
        if let Some(profiles) = executable_dir.parent() {
            candidates.push(profiles.join("release").join("libtyrus_runtime.a"));
        }
    }
    candidates.push(executable_dir.join("libtyrus_runtime.a"));
    candidates.push(executable_dir.join("../lib/tyrus/libtyrus_runtime.a"));
    candidates
}

/// Whether the staticlib sits directly in a Cargo `debug/` profile directory.
///
/// Path-shaped on purpose: the archive itself carries no profile marker. Only
/// the directory holding it is read, never the whole path, an ancestor may be
/// named `debug` for unrelated reasons. An installed compiler never reaches
/// here anyway: its staticlib answers as the first candidate, from a directory
/// named neither `debug` nor `release`.
fn runtime_library_is_unoptimized(path: &Path) -> bool {
    path.parent()
        .and_then(Path::file_name)
        .is_some_and(|directory| directory == "debug")
}

fn find_development_runtime_library(executable_dir: &Path) -> Option<PathBuf> {
    let deps = executable_dir.join("deps");
    let mut candidates = std::fs::read_dir(deps)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("libtyrus_runtime-") && name.ends_with(".a"))
        })
        .filter_map(|path| {
            let modified = path.metadata().ok()?.modified().ok()?;
            Some((modified, path))
        })
        .collect::<Vec<_>>();
    candidates.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
    candidates.pop().map(|(_, path)| path)
}

#[derive(Debug, Default, PartialEq, Eq)]
struct TestOptions {
    entry: Option<PathBuf>,
}

fn test_options_from(args: &[String]) -> Result<TestOptions, String> {
    let mut options = TestOptions::default();
    for arg in args {
        let arg = arg.as_str();
        match arg {
            other if other.starts_with('-') => {
                return Err(format!("error: unknown option `{other}` for `tyrus test`"));
            }
            path => {
                if options.entry.is_some() {
                    return Err(format!(
                        "error: `tyrus test` takes at most one path, and `{path}` is the second"
                    ));
                }
                options.entry = Some(PathBuf::from(path));
            }
        }
    }
    Ok(options)
}

fn discover_test_files(dir: &Path) -> Vec<PathBuf> {
    fn walk(path: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(path) else {
            return;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if kind.is_dir() {
                if name.starts_with('.') || name == "target" {
                    continue;
                }
                walk(&entry.path(), found);
            } else if kind.is_file() && tyrus_core::test::is_test_file(&entry.path()) {
                found.push(entry.path());
            }
        }
    }

    let mut found = Vec::new();
    walk(dir, &mut found);
    found.sort();
    found
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct TestCounts {
    passed: u64,
    failed: u64,
    skipped: u64,
    todo: u64,
}

const TEST_SUMMARY_SEPARATOR: &str = "----------------------------------------";

fn format_test_count(count: u64, label: &str, color_code: &str, color: bool) -> String {
    let number = if color && count > 0 {
        format!("\u{1b}[1;{color_code}m{count}\u{1b}[0m")
    } else {
        count.to_string()
    };
    format!("{number} {label}")
}

fn format_test_counts(counts: TestCounts, color: bool) -> String {
    let mut summary = format!(
        "Tests: {}, {}",
        format_test_count(counts.passed, "passed", "32", color),
        format_test_count(counts.failed, "failed", "31", color)
    );
    if counts.skipped > 0 {
        summary.push_str(&format!(
            ", {}",
            format_test_count(counts.skipped, "skipped", "33", color)
        ));
    }
    if counts.todo > 0 {
        summary.push_str(&format!(
            ", {}",
            format_test_count(counts.todo, "todo", "90", color)
        ));
    }
    summary
}

fn test_summary_color_enabled() -> bool {
    std::env::var_os("NO_COLOR").is_none() && std::io::stdout().is_terminal()
}

fn parse_test_report(text: &str) -> Option<TestCounts> {
    let mut fields = text
        .split_whitespace()
        .map(|field| field.parse::<u64>().ok());
    let counts = TestCounts {
        passed: fields.next()??,
        failed: fields.next()??,
        skipped: fields.next()??,
        todo: fields.next()??,
    };
    fields.next().is_none().then_some(counts)
}

/// Build the project in test mode and run the resulting binaries.
///
/// Every test file is its own binary and its own process. A file that crashes
/// (a segfault, an abort from a runtime check) takes down only its own run,
/// is reported as a failed file, and the remaining files still run.
fn cmd_test(dir: &Path, args: &[String]) {
    let options = test_options_from(args).unwrap_or_else(|message| {
        eprintln!("{message}");
        process::exit(1);
    });

    if !dir.join("tyrus.json").exists() {
        eprintln!(
            "error: `tyrus.json` not found in `{}`\nhelp: run `tyrus new <name>` to create a project, or run `tyrus test` from the project root",
            dir.display()
        );
        process::exit(1);
    }

    let entries = match &options.entry {
        Some(entry) => {
            let resolved = dir.join(entry);
            if resolved.is_dir() {
                discover_test_files(&resolved)
            } else if !resolved.exists() {
                eprintln!("error: `{}` not found", entry.display());
                process::exit(1);
            } else if !tyrus_core::test::is_test_file(&resolved) {
                let stem = resolved
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("example");
                eprintln!(
                    "error: `{}` is not a test file\nhelp: test files are named `*.test.tyr`, for example `__tests__/{stem}.test.tyr`",
                    entry.display()
                );
                process::exit(1);
            } else {
                vec![resolved]
            }
        }
        None => discover_test_files(dir),
    };
    if entries.is_empty() {
        eprintln!(
            "No tests found.\nhelp: a test file is any file named `*.test.tyr`; `__tests__/` is the conventional folder for them"
        );
        process::exit(1);
    }

    let mut environment: Vec<(&str, String)> = Vec::new();

    let jobs = effective_jobs(entries.len());
    if jobs > 1 {
        run_test_files_in_parallel(dir, &entries, jobs);
        return;
    }

    let inherited_report = env::var_os("TYRUS_TEST_REPORT").map(PathBuf::from);
    let is_child = env::var_os("TYRUS_TEST_CHILD").is_some();
    let report_path = inherited_report.clone().unwrap_or_else(|| {
        dir.join("target")
            .join(format!(".tyrus-test-report-{}", process::id()))
    });
    environment.push((
        "TYRUS_TEST_REPORT",
        report_path.to_string_lossy().into_owned(),
    ));
    let single = entries.len() == 1;

    let mut total = TestCounts::default();
    let mut files_passed = 0u64;
    let mut files_failed = 0u64;
    let started = std::time::Instant::now();
    for entry in &entries {
        let display = entry
            .strip_prefix(dir)
            .unwrap_or(entry)
            .display()
            .to_string();
        let binary = build_test_entry(dir, entry);
        environment.retain(|(name, _)| *name != "TYRUS_TEST_SOURCE");
        let source = entry.canonicalize().unwrap_or_else(|_| entry.clone());
        environment.push(("TYRUS_TEST_SOURCE", source.to_string_lossy().into_owned()));
        if !single {
            println!("\n{display}");
            let _ = std::io::Write::flush(&mut std::io::stdout());
        }

        let _ = fs::remove_file(&report_path);
        let status = run_test_binary(&binary, &environment);
        let counts = fs::read_to_string(&report_path)
            .ok()
            .as_deref()
            .and_then(parse_test_report);
        if inherited_report.is_none() {
            let _ = fs::remove_file(&report_path);
        }

        let succeeded = status.is_some_and(|status| status.success());
        match counts {
            Some(counts) => {
                total.passed += counts.passed;
                total.failed += counts.failed;
                total.skipped += counts.skipped;
                total.todo += counts.todo;
            }
            None if succeeded => {}
            None => eprintln!("error: `{display}` exited before reporting its results"),
        }
        if succeeded {
            files_passed += 1;
        } else {
            files_failed += 1;
        }
    }

    let elapsed = started.elapsed();
    if total.passed + total.failed + total.skipped + total.todo == 0
        && files_failed == 0
        && !is_child
    {
        eprintln!(
            "No tests found.\nhelp: register tests with `test(\"name\", () => {{ ... }})` from `tyrus:test` in a `*.test.tyr` file"
        );
        process::exit(1);
    }
    if single {
        if files_failed > 0 {
            process::exit(1);
        }
        return;
    }
    let color = test_summary_color_enabled();
    println!("\n{TEST_SUMMARY_SEPARATOR}");
    println!(
        "Test files: {}, {} ({})",
        format_test_count(files_passed, "passed", "32", color),
        format_test_count(files_failed, "failed", "31", color),
        entries.len(),
    );
    let tests = format_test_counts(total, color);
    println!("{tests} ({:.2}s)", elapsed.as_secs_f64());
    if files_failed > 0 {
        process::exit(1);
    }
}

fn effective_jobs(files: usize) -> usize {
    std::thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .clamp(1, files.max(1))
}

struct FileRun {
    output: Option<process::Output>,
    counts: Option<TestCounts>,
}

fn run_test_files_in_parallel(dir: &Path, entries: &[PathBuf], jobs: usize) {
    let color = test_summary_color_enabled();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let runs: Vec<std::sync::Mutex<Option<FileRun>>> = (0..entries.len())
        .map(|_| std::sync::Mutex::new(None))
        .collect();
    let started = std::time::Instant::now();

    std::thread::scope(|scope| {
        for _ in 0..jobs {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some(entry) = entries.get(index) else {
                        break;
                    };
                    let report = dir
                        .join("target")
                        .join(format!(".tyrus-test-report-{}-{index}", process::id()));
                    let _ = fs::remove_file(&report);
                    let output = run_test_file_child(dir, entry, &report, color);
                    let counts = fs::read_to_string(&report)
                        .ok()
                        .as_deref()
                        .and_then(parse_test_report);
                    let _ = fs::remove_file(&report);
                    *runs[index].lock().unwrap() = Some(FileRun { output, counts });
                }
            });
        }
    });

    let mut total = TestCounts::default();
    let mut files_passed = 0u64;
    let mut files_failed = 0u64;
    for (entry, run) in entries.iter().zip(runs) {
        let display = entry
            .strip_prefix(dir)
            .unwrap_or(entry)
            .display()
            .to_string();
        println!("\n{display}");
        let Some(run) = run.into_inner().unwrap() else {
            eprintln!("error: `{display}` was never run");
            files_failed += 1;
            continue;
        };
        let succeeded = match &run.output {
            Some(output) => {
                print!("{}", String::from_utf8_lossy(&output.stdout));
                eprint!("{}", String::from_utf8_lossy(&output.stderr));
                output.status.success()
            }
            None => {
                eprintln!("error: could not run `{display}`");
                false
            }
        };
        match run.counts {
            Some(counts) => {
                total.passed += counts.passed;
                total.failed += counts.failed;
                total.skipped += counts.skipped;
                total.todo += counts.todo;
            }
            None if succeeded => {}
            None => eprintln!("error: `{display}` exited before reporting its results"),
        }
        if succeeded {
            files_passed += 1;
        } else {
            files_failed += 1;
        }
    }

    let elapsed = started.elapsed();
    if total.passed + total.failed + total.skipped + total.todo == 0 && files_failed == 0 {
        eprintln!(
            "No tests found.\nhelp: register tests with `test(\"name\", () => {{ ... }})` from `tyrus:test` in a `*.test.tyr` file"
        );
        process::exit(1);
    }
    println!("\n{TEST_SUMMARY_SEPARATOR}");
    println!(
        "Test files: {}, {} ({})",
        format_test_count(files_passed, "passed", "32", color),
        format_test_count(files_failed, "failed", "31", color),
        entries.len(),
    );
    let tests = format_test_counts(total, color);
    println!("{tests} ({:.2}s)", elapsed.as_secs_f64());
    if files_failed > 0 {
        process::exit(1);
    }
}

fn run_test_file_child(
    dir: &Path,
    entry: &Path,
    report: &Path,
    color: bool,
) -> Option<process::Output> {
    let executable = env::current_exe().ok()?;
    let relative = entry.strip_prefix(dir).unwrap_or(entry);
    let mut command = process::Command::new(executable);
    command.arg("test").arg(relative).current_dir(dir);
    command.env("TYRUS_TEST_COLOR", if color { "always" } else { "never" });
    command.env("TYRUS_TEST_CHILD", "1");
    command.env("TYRUS_TEST_REPORT", report);
    command.output().ok()
}

fn build_test_entry(dir: &Path, entry: &Path) -> PathBuf {
    cmd_build(
        dir,
        false,
        false,
        true,
        Some(entry),
        codegen::CompileTarget::Native,
        false,
        compile::PgoMode::Off,
    )
}

fn run_test_binary(binary: &Path, environment: &[(&str, String)]) -> Option<process::ExitStatus> {
    let mut command = process::Command::new(binary);
    for (name, value) in environment {
        command.env(name, value);
    }
    match command.status() {
        Ok(status) => Some(status),
        Err(error) => {
            eprintln!("error: could not run `{}`: {error}", binary.display());
            None
        }
    }
}

fn cmd_run(binary: &Path, forwarded: &[String]) {
    cmd_run_with_env(binary, forwarded, &[]);
}

fn cmd_run_with_env(binary: &Path, forwarded: &[String], environment: &[(&str, String)]) {
    let mut command = process::Command::new(binary);
    command.args(forwarded);
    for (name, value) in environment {
        command.env(name, value);
    }
    let status = command.status().unwrap_or_else(|e| {
        eprintln!("error: could not run `{}`: {e}", binary.display());
        process::exit(1);
    });

    if !status.success() {
        process::exit(status.code().unwrap_or(1));
    }
}

fn find_clang() -> String {
    if let Some(clang) = std::env::var_os("TYRUS_CLANG") {
        return clang.to_string_lossy().into_owned();
    }
    if let Some(clang) = option_env!("TYRUS_TOOLCHAIN_CLANG") {
        if std::path::Path::new(clang).is_file() {
            return clang.to_string();
        }
    }
    for candidate in &[
        "clang-22", "clang-21", "clang-20", "clang-19", "clang-18", "clang",
    ] {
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

fn find_llc() -> String {
    if let Some(llc) = option_env!("TYRUS_TOOLCHAIN_LLC") {
        if Path::new(llc).is_file() {
            return llc.to_string();
        }
    }
    for candidate in &["llc-22", "llc-21", "llc-20", "llc-19", "llc-18", "llc"] {
        if process::Command::new(candidate)
            .arg("--version")
            .output()
            .is_ok()
        {
            return candidate.to_string();
        }
    }
    "llc".to_string()
}

fn find_wasm_ld() -> String {
    if let Some(wasm_ld) = option_env!("TYRUS_TOOLCHAIN_WASM_LD") {
        if Path::new(wasm_ld).is_file() {
            return wasm_ld.to_string();
        }
    }
    for candidate in &["wasm-ld-17", "wasm-ld-16", "wasm-ld"] {
        if process::Command::new(candidate)
            .arg("--version")
            .output()
            .is_ok()
        {
            return candidate.to_string();
        }
    }
    "wasm-ld".to_string()
}

/// Find the WASM runtime staticlib for linking.
fn find_wasm_runtime_library() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("TYRUS_WASM_RUNTIME_LIB").map(PathBuf::from) {
        if path.is_file() {
            return Some(path);
        }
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

#[cfg(test)]
mod tests {
    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(std::string::ToString::to_string).collect()
    }

    #[test]
    fn test_options_take_one_path() {
        let options = super::test_options_from(&strings(&["tests/a.test.tyr"])).unwrap();
        assert_eq!(
            options,
            super::TestOptions {
                entry: Some(std::path::PathBuf::from("tests/a.test.tyr")),
            }
        );
        assert_eq!(
            super::test_options_from(&[]).unwrap(),
            super::TestOptions::default()
        );
    }

    #[test]
    fn test_options_reject_malformed_input() {
        for flag in [
            "--nope",
            "--release",
            "--filter",
            "--bail",
            "--ci",
            "--color",
            "--jobs",
        ] {
            let unknown = super::test_options_from(&strings(&[flag])).unwrap_err();
            assert!(
                unknown.contains(&format!("unknown option `{flag}`")),
                "{unknown}"
            );
        }
        let two = super::test_options_from(&strings(&["a.test.tyr", "b.test.tyr"])).unwrap_err();
        assert!(two.contains("`b.test.tyr` is the second"), "{two}");
    }

    #[test]
    fn test_report_parses_only_the_exact_shape() {
        assert_eq!(
            super::parse_test_report("3 1 2 4\n"),
            Some(super::TestCounts {
                passed: 3,
                failed: 1,
                skipped: 2,
                todo: 4,
            })
        );
        assert_eq!(super::parse_test_report("3 1 2"), None);
        assert_eq!(super::parse_test_report("3 1 2 4 5"), None);
        assert_eq!(super::parse_test_report("3 x 2 4"), None);
        assert_eq!(super::parse_test_report(""), None);
    }

    #[test]
    fn test_summary_colors_only_nonzero_status_counts() {
        let counts = super::TestCounts {
            passed: 21,
            failed: 1,
            skipped: 1,
            todo: 1,
        };
        assert_eq!(
            super::format_test_counts(counts, false),
            "Tests: 21 passed, 1 failed, 1 skipped, 1 todo"
        );
        assert_eq!(
            super::format_test_counts(counts, true),
            "Tests: \u{1b}[1;32m21\u{1b}[0m passed, \u{1b}[1;31m1\u{1b}[0m failed, \u{1b}[1;33m1\u{1b}[0m skipped, \u{1b}[1;90m1\u{1b}[0m todo"
        );
        assert_eq!(
            super::format_test_count(0, "failed", "31", true),
            "0 failed"
        );
    }

    #[test]
    fn test_discovery_finds_test_files_anywhere_and_skips_build_output() {
        let root = std::env::temp_dir().join(format!("tyrus-discovery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in [
            "__tests__/nested",
            "src",
            "lib/deep",
            "target/debug",
            ".cache",
        ] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        for file in [
            "__tests__/nested/b.test.tyr",
            "__tests__/a.test.tyr",
            "src/c.test.tyr",
            "src/main.tyr",
            "src/test.tyr",
            "lib/deep/d.test.tyr",
            "target/debug/skipped.test.tyr",
            ".cache/skipped.test.tyr",
        ] {
            std::fs::write(root.join(file), "").unwrap();
        }
        let found: Vec<String> = super::discover_test_files(&root)
            .into_iter()
            .map(|path| {
                path.strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(
            found,
            [
                "__tests__/a.test.tyr",
                "__tests__/nested/b.test.tyr",
                "lib/deep/d.test.tyr",
                "src/c.test.tyr",
            ]
        );
        assert!(tyrus_core::test::is_test_file(std::path::Path::new(
            "x/main.test.tyr"
        )));
        assert!(!tyrus_core::test::is_test_file(std::path::Path::new(
            "x/test.tyr"
        )));
        assert!(!tyrus_core::test::is_test_file(std::path::Path::new(
            "x/main.test.tyr.bak"
        )));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn pgo_flags_are_steps_of_one_workflow() {
        let generate = ["--release".to_string(), "--pgo-generate".to_string()];
        assert_eq!(
            pgo_mode_from(&generate, true).unwrap(),
            compile::PgoMode::Generate
        );

        let use_profile = ["--release".to_string(), "--pgo-use".to_string()];
        assert_eq!(
            pgo_mode_from(&use_profile, true).unwrap(),
            compile::PgoMode::Use
        );

        let neither = ["--release".to_string()];
        assert_eq!(
            pgo_mode_from(&neither, true).unwrap(),
            compile::PgoMode::Off
        );

        let both = ["--pgo-generate".to_string(), "--pgo-use".to_string()];
        assert!(
            pgo_mode_from(&both, true)
                .unwrap_err()
                .contains("one at a time"),
            "asking for both steps at once must be refused by name"
        );
    }

    #[test]
    fn pgo_requires_release() {
        for flag in ["--pgo-generate", "--pgo-use"] {
            let args = [flag.to_string()];
            let message = pgo_mode_from(&args, false).unwrap_err();
            assert!(
                message.contains("--release"),
                "expected the reason to name `--release`, got {message:?}"
            );
        }
    }
    use super::*;

    #[test]
    fn an_unoptimized_runtime_is_recognized_by_its_own_directory() {
        assert!(runtime_library_is_unoptimized(Path::new(
            "/w/target/debug/libtyrus_runtime.a"
        )));
        assert!(!runtime_library_is_unoptimized(Path::new(
            "/w/target/release/libtyrus_runtime.a"
        )));
        // An installed compiler's staticlib sits in neither profile directory.
        assert!(!runtime_library_is_unoptimized(Path::new(
            "/home/user/.local/lib/tyrus/libtyrus_runtime.a"
        )));
        assert!(!runtime_library_is_unoptimized(Path::new(
            "/home/debug/target/release/libtyrus_runtime.a"
        )));
    }

    #[test]
    fn installed_lto_runtime_is_used_only_when_release_lto_is_available() {
        let executable_dir = Path::new("/home/user/.cargo/bin");

        assert_eq!(
            runtime_library_candidates(executable_dir, false, false),
            vec![
                PathBuf::from("/home/user/.cargo/bin/libtyrus_runtime.a"),
                PathBuf::from("/home/user/.cargo/bin/../lib/tyrus/libtyrus_runtime.a"),
            ]
        );
        assert_eq!(
            runtime_library_candidates(executable_dir, true, true),
            vec![
                PathBuf::from("/home/user/.cargo/bin/libtyrus_runtime_lto.a"),
                PathBuf::from("/home/user/.cargo/bin/../lib/tyrus/libtyrus_runtime_lto.a"),
                PathBuf::from("/home/user/.cargo/release/libtyrus_runtime.a"),
                PathBuf::from("/home/user/.cargo/bin/libtyrus_runtime.a"),
                PathBuf::from("/home/user/.cargo/bin/../lib/tyrus/libtyrus_runtime.a"),
            ]
        );
    }

    #[test]
    fn target_parses_known_values_and_round_trips() {
        assert!(matches!(Target::parse("script"), Some(Target::Script)));
        assert!(matches!(Target::parse("cli"), Some(Target::Cli)));
        assert!(matches!(Target::parse("api"), Some(Target::Api)));
        assert!(Target::parse("web").is_none());
        assert_eq!(Target::Cli.as_str(), "cli");
    }

    #[test]
    fn run_args_accept_a_standalone_entry_and_forward_program_args() {
        let args = ["example.tyr", "--release", "--", "--verbose", "report.txt"].map(String::from);

        let (entry, release, rotate_seal_key, forwarded) = parse_run_args(&args).unwrap();
        assert_eq!(entry, Some(PathBuf::from("example.tyr")));
        assert!(release);
        assert!(!rotate_seal_key);
        assert_eq!(forwarded, vec!["--verbose", "report.txt"]);
    }

    #[test]
    fn run_args_reject_multiple_standalone_entries() {
        let args = ["first.tyr", "second.tyr"].map(String::from);
        assert_eq!(
            parse_run_args(&args),
            Err("only one standalone entry file may be specified".to_string())
        );
    }

    #[test]
    fn project_name_rejects_leading_digit_and_invalid_chars() {
        assert!(validate_project_name("my-app").is_ok());
        assert!(validate_project_name("app5").is_ok());
        assert!(validate_project_name("app_2").is_ok());
        assert!(validate_project_name("123app").is_err());
        assert!(validate_project_name("5").is_err());
        assert!(validate_project_name("").is_err());
        assert!(validate_project_name("has space").is_err());
        assert!(validate_project_name("with/slash").is_err());
    }

    #[test]
    fn init_creates_project_config_with_defaults() {
        let _guard = crate::compile::acquire_jit_lock();
        let root = std::env::temp_dir().join(format!("tyrus-init-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();

        cmd_init(&root);

        let config = fs::read_to_string(root.join("tyrus.json")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&config).unwrap();
        assert_eq!(
            value["project"]["name"],
            root.file_name().unwrap().to_str().unwrap()
        );
        assert_eq!(value["security"]["envFile"], ".env");
        assert_eq!(value["security"]["envSealed"], false);
        assert_eq!(value["imports"]["#"], "./src");
        assert!(value.get("dependencies").is_none());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn cli_target_scaffolds_a_prompts_folder() {
        let root = std::env::temp_dir().join(format!("tyrus-new-cli-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("src")).unwrap();
        write_target_sources(&root, Target::Cli);

        let setup = fs::read_to_string(root.join("src/prompts/setup.tyr")).unwrap();
        assert!(setup.contains("from \"tyrus:cli\""));
        assert!(setup.contains("export const runSetup"));
        let main = fs::read_to_string(root.join("src/main.tyr")).unwrap();
        assert!(main.contains("runSetup"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn api_target_scaffolds_an_http_server() {
        let root = std::env::temp_dir().join(format!("tyrus-new-api-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("src")).unwrap();
        write_target_sources(&root, Target::Api);

        let main = fs::read_to_string(root.join("src/main.tyr")).unwrap();
        assert!(main.contains("from \"tyrus:http\""));
        assert!(main.contains("createRouter"));
        assert!(!main.contains("registerUserRoutes"));
        for layer in [
            "routes",
            "controllers",
            "services",
            "repositories",
            "models",
            "schemas",
        ] {
            assert!(root.join("src").join(layer).is_dir());
            assert!(root.join("src").join(layer).join("user.tyr").is_file());
        }
        let routes = fs::read_to_string(root.join("src/routes/user.tyr")).unwrap();
        assert!(routes.contains("export default (router: HttpRouter): void =>"));
        assert!(routes.contains("router.get(\"/users/:id\""));
        assert!(routes.contains("router.post(\"/users\""));
        assert!(routes.contains("params: UserParams"));
        assert!(routes.contains("body: CreateUserBody"));
        assert!(routes.contains("handler: getUserController"));
        assert!(routes.contains("handler: createUserController"));
        assert!(!routes.contains("reply.status("));
        let controller = fs::read_to_string(root.join("src/controllers/user.tyr")).unwrap();
        assert!(controller.contains("from \"tyrus:http\""));
        assert!(controller.contains("HttpReply<UserResponse>"));
        assert!(controller.contains("getUserController"));
        assert!(controller.contains("createUserController"));
        assert!(controller.contains("request: GetUserRequest"));
        assert!(controller.contains("request: CreateUserRequest"));
        assert!(controller.contains("reply.status(HttpStatus.Ok).send(user);"));
        assert!(controller.contains("reply.status(HttpStatus.Created).send(user);"));
        let schemas = fs::read_to_string(root.join("src/schemas/user.tyr")).unwrap();
        assert!(schemas.contains("export interface GetUserRequest"));
        assert!(schemas.contains("export interface CreateUserRequest"));
        assert!(!root.join("src/prompts").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn api_target_lint_config_contains_recommended_architecture_rules() {
        let config = api_lint_config_json();
        let value: serde_json::Value = serde_json::from_str(&config).unwrap();
        assert_eq!(value["controller-must-send-response"], "error");
        assert_eq!(value["service-no-reply"], "error");
        assert_eq!(value["api-no-verb-in-path"], "warn");
        tyrus_lint::config::LintConfig::from_json(&config).unwrap();
    }
}
