use super::{codegen, project};
use std::fs;
use std::io::IsTerminal;
use std::path::Path;
use std::process::{self, Command, ExitStatus};
use tyrus_core::env as tyrus_env;

pub(super) fn run_project_script(
    dir: &Path,
    name: &str,
    args: &[String],
) -> Result<Option<ExitStatus>, String> {
    if !dir.join("tyrus.json").is_file() {
        return Ok(None);
    }
    let config = project::load_project(dir)?;
    let Some(script) = config.scripts.get(name) else {
        return Ok(None);
    };
    let separator = args.iter().position(|argument| argument == "--");
    let before_separator = &args[..separator.unwrap_or(args.len())];
    let script_args = &args[separator.map_or(args.len(), |index| index + 1)..];
    if !before_separator.is_empty() {
        return Err("script arguments must follow `--`".to_string());
    }
    let status = project_script_command(script, script_args)
        .current_dir(dir)
        .status()
        .map_err(|error| format!("could not run script `{name}`: {error}"))?;
    Ok(Some(status))
}

#[cfg(windows)]
fn project_script_command(script: &str, script_args: &[String]) -> Command {
    let mut command = Command::new("cmd");
    command.arg("/D").arg("/S").arg("/C");
    let mut command_line = script.to_string();
    for argument in script_args {
        command_line.push(' ');
        command_line.push_str(&quote_windows_command_argument(argument));
    }
    command.arg(command_line);
    command
}

#[cfg(not(windows))]
fn project_script_command(script: &str, script_args: &[String]) -> Command {
    let mut command = Command::new("sh");
    command
        .arg("-c")
        .arg(format!("{script} \"$@\""))
        .arg("tyrus");
    command.args(script_args);
    command
}

#[cfg(windows)]
fn quote_windows_command_argument(argument: &str) -> String {
    format!("\"{}\"", argument.replace('"', "\"\""))
}

pub(super) fn cmd_info(dir: &Path) {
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

pub(super) fn cmd_init(dir: &Path) {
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

pub(super) fn cmd_default(dir: &Path) {
    let path = dir.join("tyrus.json");
    if !path.is_file() {
        eprintln!(
            "error: tyrus.json not found in `{}`; run `tyrus --init` to create it",
            dir.display()
        );
        process::exit(1);
    }
    let project_name = dir
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("tyrus-app");
    fs::write(&path, project::default_project_config_json(project_name)).unwrap_or_else(|error| {
        eprintln!("error: could not reset tyrus.json: {error}");
        process::exit(1);
    });
    println!("  Reset tyrus.json to defaults");
}

pub(super) fn parse_compile_target(args: &[String]) -> codegen::CompileTarget {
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
pub(super) enum Target {
    Script,
    Cli,
    Api,
    Web,
}

#[derive(Clone, Copy)]
pub(super) enum NewDatabase {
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
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Target::Script => "script",
            Target::Cli => "cli",
            Target::Api => "api",
            Target::Web => "web",
        }
    }

    pub(super) fn parse(value: &str) -> Option<Target> {
        match value {
            "script" => Some(Target::Script),
            "cli" => Some(Target::Cli),
            "api" => Some(Target::Api),
            "web" => Some(Target::Web),
            _ => None,
        }
    }
}

pub(super) fn validate_project_name(name: &str) -> Result<(), &'static str> {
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

pub(super) fn resolve_project_name(name_arg: Option<&str>) -> String {
    if let Some(name) = name_arg {
        if let Err(reason) = validate_project_name(name) {
            eprintln!("error: {reason}");
            process::exit(1);
        }
        return name.to_string();
    }
    if !std::io::stdin().is_terminal() {
        eprintln!(
            "error: missing project name\nUsage: tyrus new <name> [--target script|cli|api|web] [--database none|sqlite|postgresql|mysql|mongodb] [--tailwind true|false]"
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

pub(super) fn resolve_target(target_arg: Option<&str>) -> Target {
    if let Some(target) = target_arg {
        return Target::parse(target).unwrap_or_else(|| {
            eprintln!("error: unknown target `{target}` (expected script, cli, api or web)");
            process::exit(1);
        });
    }
    if !std::io::stdin().is_terminal() {
        return Target::Script;
    }
    let choice = inquire::Select::new("Target?", vec!["script", "cli", "api", "web"])
        .with_starting_cursor(0)
        .with_help_message(
            "script: a plain program · cli: interactive prompts · api: an HTTP server · web: a frontend web application",
        )
        .prompt()
        .unwrap_or_else(|_| {
            eprintln!("error: project creation cancelled");
            process::exit(1);
        });
    Target::parse(choice).unwrap_or(Target::Script)
}

pub(super) fn resolve_new_database(target: Target, database_arg: Option<&str>) -> NewDatabase {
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

pub(super) fn resolve_new_tailwind(target: Target, tailwind_arg: Option<&str>) -> bool {
    if let Some(value) = tailwind_arg {
        if !matches!(target, Target::Web) {
            eprintln!("error: `--tailwind` is only valid with `--target web`");
            process::exit(1);
        }
        return match value {
            "true" | "yes" => true,
            "false" | "no" => false,
            _ => {
                eprintln!("error: invalid Tailwind choice `{value}` (expected true or false)");
                process::exit(1);
            }
        };
    }
    if !matches!(target, Target::Web) || !std::io::stdin().is_terminal() {
        return false;
    }
    inquire::Confirm::new("Configure Tailwind CSS?")
        .with_default(false)
        .prompt()
        .unwrap_or_else(|_| {
            eprintln!("error: project creation cancelled");
            process::exit(1);
        })
}

pub(super) fn cmd_new(
    name_arg: Option<&str>,
    target_arg: Option<&str>,
    database_arg: Option<&str>,
    tailwind_arg: Option<&str>,
) {
    let name = resolve_project_name(name_arg);
    let name = name.trim();
    let target = resolve_target(target_arg);
    let database = resolve_new_database(target, database_arg);
    let tailwind = resolve_new_tailwind(target, tailwind_arg);
    let root = Path::new(name);

    if root.exists() {
        eprintln!("error: directory `{name}` already exists");
        process::exit(1);
    }

    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("target")).unwrap();

    fs::write(
        root.join("tyrus.json"),
        new_project_config(name, target, database, tailwind),
    )
    .unwrap();
    if matches!(database, NewDatabase::Sqlite) {
        fs::create_dir_all(root.join("data")).unwrap();
    }

    let mut env = concat!(
        "# Every variable needs a `@type` and a value. Validator Decorations may be raw\n",
        "# (`@type(u32)`) or commented (`# @type(u32)`); Tyrus accepts both forms.\n",
        "# Use the commented form when another .env loader, e.g. Docker, reads this file.\n",
    )
    .to_string();
    if matches!(target, Target::Web) {
        env.push_str(concat!(
            "@type(string)\n",
            "@in([\"development\", \"production\", \"test\", \"staging\"])\n",
            "TYRUS_PUBLIC_TYRUS_ENV=development\n",
        ));
    } else {
        env.push_str(concat!(
            "@type(string)\n",
            "@in([\"development\", \"production\", \"test\", \"staging\"])\n",
            "TYRUS_ENV=development\n",
        ));
    }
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
            Target::Script | Target::Cli | Target::Web => tyrus_lint::config::default_config_json(),
        },
    )
    .unwrap();

    write_target_sources(root, target, tailwind);
    write_test_scaffold(root, target);
    if matches!(target, Target::Web) {
        for (path, formatted) in tyrus_fmt::format_project(root).unwrap_or_else(|error| {
            eprintln!("error: could not format the generated web project: {error}");
            process::exit(1);
        }) {
            fs::write(path, formatted).unwrap_or_else(|error| {
                eprintln!("error: could not write a formatted web source file: {error}");
                process::exit(1);
            });
        }
    }

    fs::write(
        root.join(".gitignore"),
        "target/\ndist/\n.env\n.env.*\n!.env*.example\n",
    )
    .unwrap();

    if matches!(target, Target::Web) && tailwind {
        println!(
            "  Preparing Tailwind CSS {}...",
            crate::tailwind::TAILWIND_VERSION
        );
        crate::tailwind::ensure_cli().unwrap_or_else(|error| {
            eprintln!("error: {error}");
            process::exit(1);
        });
    }

    println!("  Created project `{name}` ({} target)", target.as_str());
    println!();
    println!("  Get started:");
    println!("    cd {name}");
    println!(
        "    tyrus {}",
        if matches!(target, Target::Web) {
            "dev"
        } else {
            "run"
        }
    );
}

fn new_project_config(name: &str, target: Target, database: NewDatabase, tailwind: bool) -> String {
    let mut config: serde_json::Value =
        serde_json::from_str(&project::project_config_json_with_database(
            name,
            Some(target.as_str()),
            database.project_config(),
        ))
        .expect("the generated project configuration is valid JSON");
    if matches!(target, Target::Web) {
        config
            .as_object_mut()
            .expect("the generated project configuration is an object")
            .insert(
                "css".to_string(),
                serde_json::json!({ "tailwind": tailwind }),
            );
    }
    serde_json::to_string_pretty(&config).unwrap() + "\n"
}

pub(super) fn write_test_scaffold(root: &Path, target: Target) {
    fs::create_dir_all(root.join("__tests__")).unwrap();
    let header = concat!(
        "// Any file named `*.test.tyr` is a test, wherever it is in the\n",
        "// project, and `tyrus test` runs it. `__tests__/` is the conventional\n",
        "// folder; a test may also sit next to the code it covers.\n",
    );
    let body = match target {
        Target::Script => concat!(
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
        Target::Cli | Target::Api | Target::Web => concat!(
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
        Target::Script => "__tests__/example.test.tyr",
        Target::Cli | Target::Api | Target::Web => "__tests__/example.test.tyr",
    };
    fs::write(root.join(name), format!("{header}{body}")).unwrap();
}

pub(super) fn write_target_sources(root: &Path, target: Target, tailwind: bool) {
    match target {
        Target::Script => {
            fs::write(
                root.join("src/main.tyr"),
                "const main = () => {\n    print(\"Hello World!\");\n};\n",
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
        Target::Web => {
            fs::create_dir_all(root.join("src/components")).unwrap();
            fs::write(
                root.join("src/main.tyr"),
                concat!(
                    "import { mount } from \"tyrus:web\";\n",
                    "\n",
                    "import { CounterCard } from \"#/components/CounterCard\";\n",
                    "import { DocsCard } from \"#/components/DocsCard\";\n",
                    "import { HomeBrand } from \"#/components/HomeBrand\";\n",
                    "\n",
                    "export const App = () => {\n",
                    "    return (\n",
                    "        <main\n",
                    "            class=\"app-root\"\n",
                    "        >\n",
                    "            <HomeBrand />\n",
                    "            <section\n",
                    "                class=\"content-grid\"\n",
                    "                aria-label=\"Starter examples\"\n",
                    "            >\n",
                    "                <CounterCard />\n",
                    "                <DocsCard />\n",
                    "            </section>\n",
                    "            <footer\n",
                    "                class=\"app-footer\"\n",
                    "            >\n",
                    "                <span>Fine-grained updates, powered by signals.</span>\n",
                    "                <span>Made with tyrus:web</span>\n",
                    "            </footer>\n",
                    "        </main>\n",
                    "    );\n",
                    "};\n",
                    "\n",
                    "const main = () => {\n",
                    "    mount(\"#app\", <App />);\n",
                    "};\n",
                ),
            )
            .unwrap();
            let counter_source = concat!(
                "import { signal } from \"tyrus:web\";\n",
                "import { Minus } from \"#/components/icons/Minus\";\n",
                "import { Plus } from \"#/components/icons/Plus\";\n",
                "\n",
                "export const CounterCard = () => {\n",
                "    let [count, setCount] = signal<i32>(0);\n",
                "\n",
                "    return (\n",
                "        <section\n",
                "            class=\"counter-card\"\n",
                "            aria-labelledby=\"counter-title\"\n",
                "        >\n",
                "            <div\n",
                "                class=\"counter-heading\"\n",
                "            >\n",
                "                <div>\n",
                "                    <p class=\"counter-label\">Interactive demo</p>\n",
                "                    <h2 id=\"counter-title\">Signal counter</h2>\n",
                "                </div>\n",
                "            </div>\n",
                "            <output\n",
                "                class=\"counter-value\"\n",
                "                aria-live=\"polite\"\n",
                "                aria-label=\"Current count\"\n",
                "            >\n",
                "                {count}\n",
                "            </output>\n",
                "            <p class=\"counter-hint\">Click a control to update this value.</p>\n",
                "            <div\n",
                "                class=\"counter-actions\"\n",
                "            >\n",
                "                <button\n",
                "                    __MINUS_TAILWIND_ATTRIBUTE__\n",
                "                    type=\"button\"\n",
                "                    aria-label=\"Decrease count\"\n",
                "                    onClick={() => {\n",
                "                        return count--;\n",
                "                    }}\n",
                "                >\n",
                "                    <Minus />\n",
                "                </button>\n",
                "                <button\n",
                "                    type=\"button\"\n",
                "                    aria-label=\"Reset count\"\n",
                "                    onClick={() => {\n",
                "                        return setCount(0);\n",
                "                    }}\n",
                "                >\n",
                "                    Reset\n",
                "                </button>\n",
                "                <button\n",
                "                    __PLUS_TAILWIND_ATTRIBUTE__\n",
                "                    type=\"button\"\n",
                "                    aria-label=\"Increase count\"\n",
                "                    onClick={() => {\n",
                "                        return count++;\n",
                "                    }}\n",
                "                >\n",
                "                    <Plus />\n",
                "                </button>\n",
                "            </div>\n",
                "        </section>\n",
                "    );\n",
                "};\n",
            )
            .replace(
                "                    __MINUS_TAILWIND_ATTRIBUTE__\n",
                if tailwind {
                    "                    class=\"bg-rose-600/70 text-white hover:bg-rose-500/80\"\n"
                } else {
                    ""
                },
            )
            .replace(
                "                    __PLUS_TAILWIND_ATTRIBUTE__\n",
                if tailwind {
                    "                    class=\"bg-emerald-600/70 text-white hover:bg-emerald-500/80\"\n"
                } else {
                    ""
                },
            );
            fs::write(root.join("src/components/CounterCard.tyr"), counter_source).unwrap();
            fs::create_dir_all(root.join("src/components/icons")).unwrap();
            fs::create_dir_all(root.join("licenses")).unwrap();
            fs::write(
                root.join("licenses/lucide-LICENSE.txt"),
                include_str!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/src/main/project/assets/lucide-LICENSE.txt"
                )),
            )
            .unwrap();
            fs::write(
                root.join("src/components/icons/Minus.tyr"),
                concat!(
                    "export const Minus = () => {\n",
                    "    return (\n",
                    "        <svg\n",
                    "            class=\"counter-icon\"\n",
                    "            width=\"18\"\n",
                    "            height=\"18\"\n",
                    "            viewBox=\"0 0 24 24\"\n",
                    "            fill=\"none\"\n",
                    "            stroke=\"currentColor\"\n",
                    "            stroke-width=\"2\"\n",
                    "            stroke-linecap=\"round\"\n",
                    "            stroke-linejoin=\"round\"\n",
                    "            aria-hidden=\"true\"\n",
                    "        >\n",
                    "            <path d=\"M5 12h14\" />\n",
                    "        </svg>\n",
                    "    );\n",
                    "};\n",
                ),
            )
            .unwrap();
            fs::write(
                root.join("src/components/icons/Plus.tyr"),
                concat!(
                    "export const Plus = () => {\n",
                    "    return (\n",
                    "        <svg\n",
                    "            class=\"counter-icon\"\n",
                    "            width=\"18\"\n",
                    "            height=\"18\"\n",
                    "            viewBox=\"0 0 24 24\"\n",
                    "            fill=\"none\"\n",
                    "            stroke=\"currentColor\"\n",
                    "            stroke-width=\"2\"\n",
                    "            stroke-linecap=\"round\"\n",
                    "            stroke-linejoin=\"round\"\n",
                    "            aria-hidden=\"true\"\n",
                    "        >\n",
                    "            <path d=\"M12 5v14\" />\n",
                    "            <path d=\"M5 12h14\" />\n",
                    "        </svg>\n",
                    "    );\n",
                    "};\n",
                ),
            )
            .unwrap();
            fs::write(
                root.join("src/components/HomeBrand.tyr"),
                concat!(
                    "export const HomeBrand = () => {\n",
                    "    return (\n",
                    "        <header\n",
                    "            class=\"hero-header\"\n",
                    "        >\n",
                    "            <div class=\"brand-row\">\n",
                    "                <img\n",
                    "                    src=\"./public/tyrus-logo.png\"\n",
                    "                    alt=\"Tyrus logo\"\n",
                    "                    width=\"120\"\n",
                    "                    height=\"120\"\n",
                    "                />\n",
                    "                <span class=\"brand-name\">Tyrus</span>\n",
                    "                <span class=\"brand-divider\">/</span>\n",
                    "                <span class=\"brand-module\">web</span>\n",
                    "                <span class=\"environment-pill\">\n",
                    "                    <span class=\"environment-dot\"></span>\n",
                    "                    {process.env.TYRUS_PUBLIC_TYRUS_ENV}\n",
                    "                </span>\n",
                    "            </div>\n",
                    "            <div class=\"hero-copy\">\n",
                    "                <p class=\"eyebrow\">A native reactive UI toolkit</p>\n",
                    "                <h1 class=\"hero-title\">Build interfaces that\n",
                    "                    <span>feel instant.</span>\n",
                    "                </h1>\n",
                    "                <p class=\"hero-description\">Fine-grained signals meet familiar component syntax, compiled into a fast native web bundle.</p>\n",
                    "                <div class=\"hero-tags\">\n",
                    "                    <span>Signals</span>\n",
                    "                    <span>Components</span>\n",
                    "                    <span>Native build</span>\n",
                    "                </div>\n",
                    "            </div>\n",
                    "        </header>\n",
                    "    );\n",
                    "};\n",
                ),
            )
            .unwrap();
            fs::write(
                root.join("src/components/DocsCard.tyr"),
                concat!(
                    "export const DocsCard = () => {\n",
                    "    return (\n",
                    "        <a\n",
                    "            class=\"docs-card\"\n",
                    "            href=\"https://tyruslang.org/modules/web/\"\n",
                    "            target=\"_blank\"\n",
                    "            rel=\"noreferrer\"\n",
                    "            aria-label=\"Read the tyrus:web documentation\"\n",
                    "        >\n",
                    "            <span\n",
                    "                class=\"docs-card-icon\"\n",
                    "                aria-hidden=\"true\"\n",
                    "            >\n",
                    "                WEB\n",
                    "            </span>\n",
                    "            <span\n",
                    "                class=\"docs-card-copy\"\n",
                    "            >\n",
                    "                <strong>tyrus:web documentation</strong>\n",
                    "                <span>Signals, components, and routing</span>\n",
                    "            </span>\n",
                    "            <span\n",
                    "                class=\"docs-card-arrow\"\n",
                    "                aria-hidden=\"true\"\n",
                    "            >\n",
                    "                OPEN\n",
                    "            </span>\n",
                    "        </a>\n",
                    "    );\n",
                    "};\n",
                ),
            )
            .unwrap();
            fs::write(
                root.join("index.html"),
                concat!(
                    "<!DOCTYPE html>\n",
                    "<html lang=\"en\">\n",
                    "<head>\n",
                    "    <meta charset=\"UTF-8\">\n",
                    "    <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n",
                    "    <meta name=\"theme-color\" content=\"#0f172a\">\n",
                    "    <title>Tyrus Web Starter</title>\n",
                    "    <link rel=\"stylesheet\" href=\"./target/web/app.css\">\n",
                    "    <link rel=\"icon\" href=\"./public/favicon.png\">\n",
                    "</head>\n",
                    "<body>\n",
                    "    <div id=\"app\"></div>\n",
                    "    <script type=\"module\" src=\"./target/web/app.js\"></script>\n",
                    "</body>\n",
                    "</html>\n",
                ),
            )
            .unwrap();
            fs::create_dir_all(root.join("public")).unwrap();
            fs::write(
                root.join("public/tyrus-logo.png"),
                include_bytes!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/docs/public/tyrus-logo.png"
                )),
            )
            .unwrap();
            fs::write(
                root.join("public/favicon.png"),
                include_bytes!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/docs/public/favicon.png"
                )),
            )
            .unwrap();
            fs::write(root.join("style.css"), WEB_STARTER_GLOBAL_CSS).unwrap();
            fs::write(
                root.join("src/components/HomeBrand.css"),
                WEB_STARTER_HOME_BRAND_CSS,
            )
            .unwrap();
            fs::write(
                root.join("src/components/DocsCard.css"),
                WEB_STARTER_DOCS_CARD_CSS,
            )
            .unwrap();
            let counter_css = if tailwind {
                WEB_STARTER_COUNTER_CSS.to_string()
            } else {
                format!("{WEB_STARTER_COUNTER_CSS}{WEB_STARTER_COUNTER_DEFAULT_BUTTON_CSS}")
            };
            fs::write(root.join("src/components/CounterCard.css"), counter_css).unwrap();
        }
    }
}

const WEB_STARTER_GLOBAL_CSS: &str = r#":root {
    color-scheme: dark;
    --bg-color: #080f1d;
    --card-bg: rgba(16, 29, 49, 0.82);
    --border-color: rgba(148, 163, 184, 0.16);
    --text-primary: #f1f5f9;
    --text-secondary: #9aabc2;
    --primary: #38bdf8;
    --primary-hover: #7dd3fc;
}

* {
    box-sizing: border-box;
    margin: 0;
    padding: 0;
}

body {
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
    background-color: var(--bg-color);
    background-image: radial-gradient(ellipse at 18% 12%, rgba(14, 116, 144, 0.2), transparent 36%), radial-gradient(ellipse at 82% 28%, rgba(79, 70, 229, 0.16), transparent 34%);
    color: var(--text-primary);
    min-height: 100vh;
    line-height: 1.5;
}

#app {
    width: 100%;
    min-height: 100vh;
}

.app-root {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 0.9fr);
    grid-template-rows: minmax(0, 1fr) auto;
    align-content: center;
    align-items: center;
    gap: 14px 28px;
    width: min(920px, 100%);
    min-height: 100vh;
    min-height: 100svh;
    margin: 0 auto;
    padding: clamp(12px, 2.5vh, 24px) 24px 12px;
}

.content-grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-items: stretch;
    align-content: center;
    gap: 12px;
}

.app-footer {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    color: #71839b;
    font-size: 11px;
}

button,
a {
    font: inherit;
}

button {
    color: inherit;
}

@media (max-width: 780px) {
    .app-root {
        grid-template-columns: minmax(0, 1fr);
        grid-template-rows: auto;
        align-content: start;
        gap: 14px;
        padding: 14px 18px 12px;
    }

    .content-grid {
        grid-column: 1;
        grid-template-columns: minmax(0, 1fr);
    }

    .app-footer {
        flex-direction: column;
        align-items: flex-start;
        gap: 4px;
    }
}

@media (max-width: 780px) and (max-height: 720px) {
    .app-root {
        gap: 10px;
        padding-top: 10px;
        padding-bottom: 8px;
    }

    .hero-tags {
        display: none;
    }

    .brand-row {
        min-height: 48px;
    }

    .brand-row img {
        width: 68px;
        height: 68px;
    }

    .hero-title {
        font-size: 31px;
    }

    .hero-description {
        font-size: 12px;
    }

    .counter-value {
        font-size: 56px;
    }
}
"#;

const WEB_STARTER_HOME_BRAND_CSS: &str = r#".hero-header {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 20px;
}

.brand-row {
    display: flex;
    min-height: 112px;
    align-items: center;
    gap: 10px;
}

.brand-row img {
    width: 112px;
    height: 112px;
    margin-right: 4px;
    object-fit: contain;
    filter: drop-shadow(0 8px 22px rgba(56, 189, 248, 0.24));
}

.brand-name {
    font-size: 18px;
    font-weight: 750;
    letter-spacing: -0.04em;
}

.brand-divider {
    color: #51647e;
}

.brand-module {
    color: #7dd3fc;
    font-size: 14px;
    font-weight: 650;
}

.environment-pill {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    margin-left: 12px;
    padding: 6px 10px;
    border: 1px solid rgba(148, 163, 184, 0.16);
    border-radius: 999px;
    color: #bdcbe0;
    background: rgba(15, 23, 42, 0.62);
    font-size: 11px;
    font-weight: 650;
    letter-spacing: 0.06em;
    text-transform: uppercase;
}

.environment-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #34d399;
    box-shadow: 0 0 12px rgba(52, 211, 153, 0.6);
}

.hero-copy {
    max-width: 720px;
}

.eyebrow {
    margin-bottom: 12px;
    color: #7dd3fc;
    font-size: 11px;
    font-weight: 750;
    letter-spacing: 0.16em;
    text-transform: uppercase;
}

.hero-title {
    max-width: 700px;
    font-size: clamp(36px, 4.4vw, 52px);
    font-weight: 750;
    letter-spacing: -0.065em;
    line-height: 0.98;
}

.hero-title span {
    display: block;
    color: #7dd3fc;
}

.hero-description {
    max-width: 560px;
    margin-top: 12px;
    color: var(--text-secondary);
    font-size: clamp(14px, 1.5vw, 16px);
}

.hero-tags {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 15px;
}

.hero-tags span {
    padding: 6px 10px;
    border: 1px solid rgba(148, 163, 184, 0.15);
    border-radius: 999px;
    color: #bfcee2;
    background: rgba(15, 23, 42, 0.52);
    font-size: 11px;
    font-weight: 600;
}

@media (max-width: 780px) {
    .hero-header {
        gap: 14px;
    }

    .brand-row {
        flex-wrap: wrap;
        min-height: 60px;
    }

    .brand-row img {
        width: 60px;
        height: 60px;
    }

    .environment-pill {
        margin-left: 0;
    }

    .hero-title {
        font-size: clamp(38px, 9vw, 52px);
    }

    .hero-description {
        margin-top: 8px;
        font-size: 14px;
    }

    .hero-tags {
        margin-top: 12px;
    }
}
"#;

const WEB_STARTER_DOCS_CARD_CSS: &str = r#".docs-card {
    display: flex;
    width: min(100%, 240px);
    min-height: 54px;
    align-items: center;
    gap: 8px;
    padding: 7px 9px;
    border: 1px solid var(--border-color);
    border-radius: 15px;
    color: inherit;
    background: linear-gradient(145deg, rgba(18, 34, 56, 0.9), rgba(12, 23, 40, 0.82));
    text-decoration: none;
    transition: border-color 160ms ease, transform 160ms ease, box-shadow 160ms ease;
}

.docs-card:hover {
    transform: translateY(-3px);
    border-color: rgba(56, 189, 248, 0.45);
    box-shadow: 0 18px 46px rgba(2, 8, 23, 0.28);
}

.docs-card:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 4px;
}

.docs-card-icon {
    display: grid;
    width: 30px;
    height: 30px;
    flex: 0 0 auto;
    place-items: center;
    border: 1px solid rgba(56, 189, 248, 0.18);
    border-radius: 12px;
    color: #7dd3fc;
    background: rgba(2, 132, 199, 0.14);
    font-size: 12px;
    font-weight: 750;
    letter-spacing: -0.04em;
}

.docs-card-copy {
    display: grid;
    gap: 2px;
    flex: 1;
    text-align: left;
}

.docs-card-copy strong {
    font-size: 11px;
}

.docs-card-copy span {
    color: var(--text-secondary);
    font-size: 9px;
}

.docs-card-arrow {
    color: #7dd3fc;
    font-size: 16px;
    transition: transform 160ms ease;
}

.docs-card:hover .docs-card-arrow {
    transform: translateX(3px);
}
"#;

const WEB_STARTER_COUNTER_DEFAULT_BUTTON_CSS: &str = r#"
.counter-actions button {
    border: 1px solid rgba(148, 163, 184, 0.18);
}

.counter-actions button:hover {
    border-color: rgba(125, 211, 252, 0.44);
}

.counter-actions button:first-child {
    color: #fecdd3;
    background: rgba(225, 29, 72, 0.2);
}

.counter-actions button:first-child:hover {
    background: rgba(225, 29, 72, 0.34);
}

.counter-actions button:last-child {
    color: #a7f3d0;
    background: rgba(5, 150, 105, 0.2);
}

.counter-actions button:last-child:hover {
    background: rgba(5, 150, 105, 0.34);
}
"#;

const WEB_STARTER_COUNTER_CSS: &str = r#".counter-card {
    width: 100%;
    min-height: 0;
    padding: 20px;
    border: 1px solid rgba(148, 163, 184, 0.18);
    border-radius: 22px;
    background: linear-gradient(155deg, rgba(21, 38, 62, 0.94), rgba(11, 22, 39, 0.9));
    box-shadow: 0 24px 70px rgba(0, 0, 0, 0.28), inset 0 1px rgba(255, 255, 255, 0.04);
    backdrop-filter: blur(18px);
}

.counter-heading {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
}

.counter-label {
    margin-bottom: 5px;
    color: #7dd3fc;
    font-size: 10px;
    font-weight: 750;
    letter-spacing: 0.15em;
    text-transform: uppercase;
}

.counter-heading h2 {
    font-size: 18px;
    font-weight: 650;
    letter-spacing: -0.03em;
}

.counter-value {
    display: block;
    margin: 16px 0 2px;
    color: #f8fafc;
    font-size: clamp(62px, 9vw, 88px);
    font-variant-numeric: tabular-nums;
    font-weight: 750;
    letter-spacing: -0.075em;
    line-height: 1;
}

.counter-hint {
    margin-bottom: 16px;
    color: var(--text-secondary);
    font-size: 12px;
}

.counter-actions {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    gap: 10px;
}

.counter-actions button {
    min-height: 44px;
    padding: 0 14px;
    border-radius: 14px;
    cursor: pointer;
    font-weight: 650;
    transition: background 140ms ease, transform 140ms ease;
}

.counter-actions button:first-child,
.counter-actions button:last-child {
    min-width: 58px;
    font-size: 24px;
}

.counter-icon {
    display: block;
}

.counter-actions button:hover {
    transform: translateY(-1px);
}

.counter-actions button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 3px;
}

@media (max-width: 640px) {
    .counter-card {
        padding: 16px;
    }

    .counter-actions {
        gap: 8px;
    }

    .counter-value {
        margin-top: 12px;
        font-size: clamp(56px, 17vw, 72px);
    }

    .counter-hint {
        margin-bottom: 12px;
    }
}
"#;

pub(super) fn api_lint_config_json() -> String {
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

#[cfg(test)]
mod web_target_tests {
    use super::{
        NewDatabase, Target, WEB_STARTER_COUNTER_CSS, WEB_STARTER_COUNTER_DEFAULT_BUTTON_CSS,
        new_project_config, resolve_new_tailwind,
    };

    #[test]
    fn tailwind_starter_styles_do_not_override_border_utilities() {
        let shared_button_rule = WEB_STARTER_COUNTER_CSS
            .split(".counter-actions button {")
            .nth(1)
            .expect("starter should define shared button styles")
            .split('}')
            .next()
            .expect("shared button rule should close");
        assert!(!shared_button_rule.contains("border:"));
        assert!(!WEB_STARTER_COUNTER_CSS.contains("border-color:"));
        assert!(WEB_STARTER_COUNTER_DEFAULT_BUTTON_CSS.contains("border: 1px solid"));
    }

    #[test]
    fn web_template_serializes_the_tailwind_setting() {
        let config: serde_json::Value = serde_json::from_str(&new_project_config(
            "app",
            Target::Web,
            NewDatabase::None,
            true,
        ))
        .unwrap();
        assert_eq!(config["project"]["target"], "web");
        assert_eq!(config["css"]["tailwind"], true);
    }

    #[test]
    fn tailwind_cli_choice_is_parsed_without_prompting() {
        assert!(resolve_new_tailwind(Target::Web, Some("true")));
        assert!(!resolve_new_tailwind(Target::Web, Some("false")));
    }
}
