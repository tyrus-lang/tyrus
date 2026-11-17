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
            fs::create_dir_all(root.join("src/pages")).unwrap();
            fs::create_dir_all(root.join("src/components")).unwrap();
            fs::write(
                root.join("src/main.tyr"),
                concat!(
                    "import { mount } from \"tyrus:web\";\n",
                    "\n",
                    "import { CounterCard as Counter } from \"#/components/counter\";\n",
                    "import { DocsCard, HomeBrand } from \"#/pages/home\";\n",
                    "\n",
                    "export const App = () => {\n",
                    "    return (\n",
                    "        <main class=\"app-container\">\n",
                    "            <HomeBrand />\n",
                    "            <Counter />\n",
                    "            <DocsCard />\n",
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
                    "\n",
                    "export const CounterCard = () => {\n",
                    "    let [count, setCount] = signal<i32>(0);\n",
                    "\n",
                    "    return (\n",
                    "        <section class=\"counter-card\" aria-label=\"Counter\">\n",
                    "            <p class=\"counter-label\">Count</p>\n",
                    "            <output class=\"counter-value\" aria-live=\"polite\">{count}</output>\n",
                    "            <div class=\"counter-actions\">\n",
                    "                <button __MINUS_TAILWIND_CLASSES__ type=\"button\" aria-label=\"Decrease count\" onClick={() => count--}>-</button>\n",
                    "                <button type=\"button\" aria-label=\"Reset count\" onClick={() => setCount(0)}>Reset</button>\n",
                    "                <button __PLUS_TAILWIND_CLASSES__ type=\"button\" aria-label=\"Increase count\" onClick={() => count++}>+</button>\n",
                    "            </div>\n",
                    "        </section>\n",
                    "    );\n",
                    "};\n",
            )
            .replace(
                "__MINUS_TAILWIND_CLASSES__",
                if tailwind {
                    "class=\"bg-rose-600 text-white hover:bg-rose-500\""
                } else {
                    ""
                },
            )
            .replace(
                "__PLUS_TAILWIND_CLASSES__",
                if tailwind {
                    "class=\"bg-emerald-600 text-white hover:bg-emerald-500\""
                } else {
                    ""
                },
            )
            ;
            fs::write(root.join("src/components/counter.tyr"), counter_source).unwrap();
            fs::write(
                root.join("src/pages/home.tyr"),
                concat!(
                    "export const HomeBrand = () => {\n",
                    "    return (\n",
                    "        <header class=\"app-header\">\n",
                    "            <img src=\"./public/tyrus-logo.png\" alt=\"Tyrus logo\" width=\"96\" height=\"96\" />\n",
                    "            <div><p class=\"eyebrow\">TYRUS:WEB | {process.env.TYRUS_PUBLIC_TYRUS_ENV}</p><h1>Reactive web, natively.</h1></div>\n",
                    "        </header>\n",
                    "    );\n",
                    "};\n",
                    "\n",
                    "export const DocsCard = () => (\n",
                    "    <a class=\"docs-card\" href=\"https://tyruslang.org/modules/web/\" target=\"_blank\" rel=\"noreferrer\" aria-label=\"Read the tyrus:web documentation\">\n",
                    "        <span class=\"docs-card-icon\" aria-hidden=\"true\">WEB</span>\n",
                    "        <span class=\"docs-card-copy\"><strong>tyrus:web documentation</strong><span>Signals, components, and routing</span></span>\n",
                    "    </a>\n",
                    ");\n",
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
                    "    <meta name=\"theme-color\" content=\"#10151d\">\n",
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
            fs::write(root.join("src/main.css"), WEB_STARTER_MAIN_CSS).unwrap();
            fs::write(root.join("src/pages/home.css"), WEB_STARTER_PAGE_CSS).unwrap();
            let counter_css = if tailwind {
                WEB_STARTER_COUNTER_CSS.to_string()
            } else {
                format!("{WEB_STARTER_COUNTER_CSS}{WEB_STARTER_COUNTER_DEFAULT_BUTTON_CSS}")
            };
            fs::write(root.join("src/components/counter.css"), counter_css).unwrap();
        }
    }
}

const WEB_STARTER_GLOBAL_CSS: &str = "* {\n    box-sizing: border-box;\n}\n\nhtml,\nbody {\n    min-height: 100%;\n}\n\nbody {\n    min-width: 320px;\n    margin: 0;\n    color: #f2f5f9;\n    background: radial-gradient(ellipse at 50% 0, #2a4052, #10151d 64%);\n    font-family: Inter, ui-sans-serif, system-ui, sans-serif;\n}\n\nbutton,\na {\n    font: inherit;\n}\n";

const WEB_STARTER_MAIN_CSS: &str = ".app-container {\n    display: flex;\n    width: min(560px, calc(100% - 40px));\n    min-height: 100vh;\n    flex-direction: column;\n    align-items: center;\n    justify-content: center;\n    gap: 20px;\n    margin: 0 auto;\n    padding: 48px 0;\n}\n";

const WEB_STARTER_PAGE_CSS: &str = ".app-header {\n    display: flex;\n    flex-direction: column;\n    align-items: center;\n    gap: 16px;\n    margin-bottom: 8px;\n    text-align: center;\n}\n\n.app-header img {\n    width: 96px;\n    height: 96px;\n    object-fit: contain;\n    filter: drop-shadow(0 12px 30px #70d6ad30);\n}\n\n.eyebrow {\n    margin: 0;\n    color: #9eb0c5;\n    font-size: 12px;\n    font-weight: 700;\n    letter-spacing: .14em;\n    text-transform: uppercase;\n}\n\nh1 {\n    margin: 8px 0 0;\n    font-size: clamp(28px, 7vw, 40px);\n    letter-spacing: -.04em;\n}\n\n.docs-card {\n    display: flex;\n    width: 100%;\n    min-height: 76px;\n    align-items: center;\n    gap: 16px;\n    padding: 16px 20px;\n    border: 1px solid #ffffff1c;\n    border-radius: 18px;\n    color: inherit;\n    background: #ffffff08;\n    text-decoration: none;\n    transition: border-color 140ms ease, background 140ms ease, transform 140ms ease;\n}\n\n.docs-card:hover {\n    transform: translateY(-1px);\n    border-color: #70d6ad80;\n    background: #70d6ad0d;\n}\n\n.docs-card-icon {\n    display: grid;\n    width: 40px;\n    height: 40px;\n    flex: 0 0 auto;\n    place-items: center;\n    border-radius: 12px;\n    color: #8fe0bb;\n    background: #70d6ad18;\n    font-size: 20px;\n}\n\n.docs-card-copy {\n    display: grid;\n    gap: 4px;\n    text-align: left;\n}\n\n.docs-card-copy strong {\n    font-size: 14px;\n}\n\n.docs-card-copy span {\n    color: #9eb0c5;\n    font-size: 12px;\n}\n";

const WEB_STARTER_COUNTER_DEFAULT_BUTTON_CSS: &str = "\n.counter-actions button {\n    color: inherit;\n    background: #ffffff0c;\n}\n\n.counter-actions button:hover {\n    background: #70d6ad1a;\n}\n";

const WEB_STARTER_COUNTER_CSS: &str = ".counter-card {\n    width: 100%;\n    padding: 30px;\n    border: 1px solid #ffffff24;\n    border-radius: 24px;\n    background: linear-gradient(145deg, #ffffff12, #ffffff07);\n    box-shadow: 0 28px 90px #0005;\n    text-align: center;\n    backdrop-filter: blur(14px);\n}\n\n.counter-label {\n    margin: 0 0 10px;\n    color: #9eb0c5;\n    font-size: 12px;\n    font-weight: 700;\n    letter-spacing: .14em;\n    text-transform: uppercase;\n}\n\n.counter-value {\n    display: block;\n    margin-bottom: 24px;\n    font-size: clamp(64px, 14vw, 88px);\n    font-variant-numeric: tabular-nums;\n    font-weight: 700;\n    letter-spacing: -.06em;\n    line-height: 1.1;\n}\n\n.counter-actions {\n    display: flex;\n    justify-content: center;\n    gap: 12px;\n}\n\n.counter-actions button {\n    min-height: 48px;\n    padding: 0 20px;\n    border: 1px solid #ffffff2b;\n    border-radius: 12px;\n    cursor: pointer;\n    transition: border-color 140ms ease, background 140ms ease, transform 140ms ease;\n}\n\n.counter-actions button:first-child,\n.counter-actions button:last-child {\n    min-width: 56px;\n    font-size: 22px;\n}\n\n.counter-actions button:hover {\n    transform: translateY(-1px);\n    border-color: #70d6ad;\n}\n\n@media (max-width: 420px) {\n    .counter-card {\n        padding: 24px 16px;\n    }\n\n    .counter-actions {\n        gap: 8px;\n    }\n\n    .counter-actions button {\n        padding: 0 14px;\n    }\n}\n";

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
    use super::{NewDatabase, Target, new_project_config, resolve_new_tailwind};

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
