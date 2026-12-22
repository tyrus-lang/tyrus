//! A program means the same in a browser as it does natively: the fixtures are
//! built for both targets and must print the same lines.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Project {
    root: PathBuf,
}

impl Project {
    /// A project for `target` whose files under `src` are `sources`.
    fn new(name: &str, target: &str, sources: &[(String, String)]) -> Self {
        let root = std::env::temp_dir().join(format!(
            "tyrus-web-parity-{}-{name}-{target}",
            std::process::id()
        ));
        fs::create_dir_all(root.join("src")).unwrap();
        for (file, source) in sources {
            fs::write(root.join("src").join(file), source).unwrap();
        }
        fs::write(
            root.join("tyrus.json"),
            format!(
                r#"{{ "project": {{ "name": "parity", "version": "0.1.0", "target": "{target}" }} }}"#
            ),
        )
        .unwrap();
        fs::write(
            root.join("index.html"),
            "<!doctype html><html><head></head><body><div id=\"app\"></div></body></html>",
        )
        .unwrap();
        fs::write(root.join("package.json"), r#"{ "type": "module" }"#).unwrap();
        Self { root }
    }

    fn run(&self, program: &str, args: &[&str]) -> Output {
        Command::new(program)
            .args(args)
            .current_dir(&self.root)
            .output()
            .unwrap()
    }

    fn build(&self) -> Result<(), String> {
        let output = self.run(env!("CARGO_BIN_EXE_tyrus"), &["build"]);
        if output.status.success() {
            return Ok(());
        }
        Err(format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// What `output` shows, with the message of a program that stopped reduced to
/// its first line: each runtime adds its own frames to it.
fn shown(output: &Output) -> (bool, String, String) {
    let errors = String::from_utf8_lossy(&output.stderr);
    let message = if output.status.success() {
        errors.into_owned()
    } else {
        errors
            .lines()
            .find_map(|line| line.split_once("TyrusPanic: ").map(|(_, message)| message))
            .or_else(|| errors.lines().next())
            .unwrap_or_default()
            .trim_start_matches("tyrus runtime error: ")
            .trim_start_matches("error: ")
            .to_string()
    };
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        message,
    )
}

/// Builds and runs the same sources on both targets.
fn run_both(name: &str, sources: &[(String, String)]) -> [(bool, String, String); 2] {
    let native = Project::new(name, "script", sources);
    let web = Project::new(name, "web", sources);
    for (project, target) in [(&native, "native"), (&web, "web")] {
        if let Err(error) = project.build() {
            panic!("{name}: the {target} build failed\n{error}");
        }
    }
    [
        shown(&native.run("./target/debug/parity", &[])),
        shown(&web.run("node", &["dist/app.js"])),
    ]
}

fn fixtures(directory: &str) -> Vec<(String, String)> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(directory);
    let mut fixtures = fs::read_dir(directory)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            (
                path.file_stem().unwrap().to_string_lossy().into_owned(),
                fs::read_to_string(path).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    fixtures.sort();
    assert!(!fixtures.is_empty());
    fixtures
}

fn node_is_missing() -> bool {
    let missing = Command::new("node").arg("--version").output().is_err();
    if missing {
        eprintln!("skipped: node is not installed");
    }
    missing
}

/// Every fixture is a module of one program, because linking a native program
/// costs more than running all of them.
#[test]
fn a_program_prints_the_same_natively_and_on_the_web() {
    if node_is_missing() {
        return;
    }
    let mut imports = String::new();
    let mut calls = String::new();
    let mut sources = Vec::new();
    for (index, (name, source)) in fixtures("web_parity").into_iter().enumerate() {
        let is_async = source.contains("async function main(");
        let module = source
            .replace("async function main(", "export async function run(")
            .replace("\nfunction main(", "\nexport function run(");
        let module = match module.strip_prefix("function main(") {
            Some(rest) => format!("export function run({rest}"),
            None => module,
        };
        imports.push_str(&format!(
            "import {{ run as run{index} }} from \"./{name}\";\n"
        ));
        let call = if is_async { "await " } else { "" };
        calls.push_str(&format!(
            "    print(\"### {name}\");\n    printError(\"### {name}\");\n    {call}run{index}();\n"
        ));
        sources.push((format!("{name}.tyr"), module));
    }
    sources.push((
        "main.tyr".to_string(),
        format!("{imports}\nasync function main(): Promise<void> {{\n{calls}}}\n"),
    ));

    let [native, web] = run_both("programs", &sources);
    assert!(native.0, "the native program failed: {}", native.2);
    for (native, web) in [(&native.1, &web.1), (&native.2, &web.2)] {
        for (native, web) in native.split("### ").zip(web.split("### ")) {
            assert_eq!(native, web, "left is native, right is the web");
        }
        assert_eq!(native.len(), web.len());
    }
    assert!(web.0);
}

/// A program that stops says why in the same words.
#[test]
fn a_program_stops_the_same_natively_and_on_the_web() {
    if node_is_missing() {
        return;
    }
    std::thread::scope(|scope| {
        for (name, source) in fixtures("web_parity_stops") {
            scope.spawn(move || {
                let [native, web] = run_both(&name, &[("main.tyr".to_string(), source)]);
                assert!(!native.0, "{name} should stop");
                assert_eq!(native, web, "{name}: left is native, right is the web");
            });
        }
    });
}
