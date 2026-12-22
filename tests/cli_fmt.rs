//! `tyrus fmt` followed by `tyrus fmt` and by `tyrus check`: formatting a
//! project that compiles leaves one that compiles, and doing it again changes
//! nothing.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const MAIN: &str = r##"import { createRouter, HttpError, HttpReply, HttpRequest, HttpRouter, HttpServer } from "tyrus:http";
import { Card } from "./card";
import { Severity, describe, unused } from "./severity";

interface Wide { readonly id: i64; title: string; }

const classes = (theme: string, wall: string, dragged: i64): string =>
    (theme === "dark" ? "app dark" : "app light") + (wall === "" ? "" : " wall") + (dragged === 0 ? "" : " dragging");

const quote = (name: string): string => `"${name}"\n\t\"escaped\" \${kept} // text`;

const flags = (a: i32, b: i32): boolean => !(a === 1 || b === 2) && (a << 2) === 4 && -(-a) < (b - (a - 1));

const load = (): void => {
    const app = createRouter();
    const server = app.listen(0) onfail { return; };
    print(server.port());
    const severity: Severity = "high"; // trailing
    /* block */
    const wide: Wide = { title: "a", id: 1 };
    print(describe(severity), wide.title, wide.id);
};

const main = (): void => {
    print(classes("dark", "x", 1)); print(quote("n")); print(flags(1, 2));
    const list: (string | i32)[] = ["a", 1]; print(list.length);
    load();
};
"##;

const CARD: &str = r#"import { db } from "tyrus:db";

@model("cards", { snakeCase: true })
export interface Card {
    @minLength(1) @unique title: string;
    @column("column_id") columnId: i64;
    @default("open") status: string;
}
"#;

const SEVERITY: &str = r#"export type Severity = "low" | "high";
export const describe = (severity: Severity): string => severity === "high" ? "now" : "later";
export const unused = (): i32 => 1;
"#;

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        let name = format!("tyrus-cli-fmt-{}", std::process::id());
        let root = std::env::temp_dir().join(&name);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("tyrus.json"),
            format!(
                r#"{{
  "project": {{ "name": "{name}", "version": "0.1.0", "authors": [], "description": "formatter integration test" }},
  "security": {{ "envFile": ".env", "envSealed": false }},
  "database": {{ "backend": "sqlite", "path": "./data.sqlite" }},
  "dependencies": {{}}
}}
"#
            ),
        )
        .unwrap();
        fs::write(root.join(".env"), "").unwrap();
        for (file, source) in [
            ("main.tyr", MAIN),
            ("card.tyr", CARD),
            ("severity.tyr", SEVERITY),
        ] {
            fs::write(root.join("src").join(file), source).unwrap();
        }
        Self(root)
    }

    fn run(&self, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_tyrus"))
            .args(arguments)
            .current_dir(&self.0)
            .output()
            .unwrap()
    }

    fn succeeds(&self, arguments: &[&str]) {
        let output = self.run(arguments);
        assert!(
            output.status.success(),
            "`tyrus {}` failed:\n{}\n{}",
            arguments.join(" "),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn source(&self, file: &str) -> String {
        fs::read_to_string(self.0.join("src").join(Path::new(file))).unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_project_still_checks_after_it_is_formatted_twice() {
    let project = Project::new();
    project.succeeds(&["check"]);
    project.succeeds(&["fmt"]);
    let files = ["main.tyr", "card.tyr", "severity.tyr"];
    let once = files.map(|file| project.source(file));
    project.succeeds(&["check"]);
    project.succeeds(&["fmt"]);
    assert_eq!(once, files.map(|file| project.source(file)));
    project.succeeds(&["fmt", "--check"]);
    project.succeeds(&["check"]);

    let [main, card, _] = once;
    assert!(main.contains("    HttpServer,\n"), "{main}");
    assert!(main.contains("import { Severity, describe }"), "{main}");
    assert!(
        main.contains(r#"`"${name}"\n\t\"escaped\" \${kept} // text`"#),
        "{main}"
    );
    for decorator in [
        "@model(\"cards\", { snakeCase: true })\nexport interface Card {",
        "@unique\n",
        "@column(\"column_id\")\n",
        "@default(\"open\")\n",
    ] {
        assert!(card.contains(decorator), "{decorator}\n{card}");
    }
    assert!(!card.contains("createdAt"), "{card}");
}
