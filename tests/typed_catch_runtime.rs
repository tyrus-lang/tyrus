//! Native end-to-end coverage for typed `catch` dispatch: a thrown value
//! carries the identity of its type, a `catch` takes only what it names, and
//! anything else is passed on to the next enclosing `catch`.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

struct CatchProject {
    root: PathBuf,
    name: String,
}

impl CatchProject {
    fn new(source: &str) -> Self {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let name = format!("typed-catch-runtime-{suffix}");
        let root = std::env::temp_dir().join(&name);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("tyrus.json"),
            format!(
                r#"{{
  "project": {{ "name": "{name}", "version": "0.1.0", "authors": [], "description": "Typed catch integration test" }},
  "security": {{ "envFile": ".env", "envSealed": false }},
  "dependencies": {{}}
}}
"#
            ),
        )
        .unwrap();
        fs::write(root.join(".env"), "").unwrap();
        fs::write(root.join("src/main.tyr"), source).unwrap();
        Self { root, name }
    }

    fn build(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_tyrus"))
            .arg("build")
            .current_dir(&self.root)
            .output()
            .unwrap()
    }

    fn run(&self) -> Output {
        Command::new(self.root.join("target").join(&self.name))
            .current_dir(&self.root)
            .output()
            .unwrap()
    }

    fn build_and_run(&self) -> Output {
        let build = self.build();
        assert!(
            build.status.success(),
            "build failed:\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&build.stdout),
            String::from_utf8_lossy(&build.stderr)
        );
        self.run()
    }
}

impl Drop for CatchProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn a_union_catch_reads_the_fields_of_the_variant_that_was_thrown() {
    // The value reached the handler laid out as the union before the value
    // carried its type, so `error.code` read the union's bytes and printed an
    // empty line.
    let project = CatchProject::new(
        r#"import { FsError, readFileSync } from "tyrus:fs";
import { StreamError } from "tyrus:stream";

const main = (): void => {
    try {
        const text: string = readFileSync("missing-file.txt");
        console.log(text);
    } catch (error: FsError | StreamError) {
        console.log(error.code);
    }
};
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "ERR_FS_READ_FAILED\n"
    );
}

#[test]
fn a_catch_that_does_not_name_the_thrown_type_passes_it_to_the_enclosing_catch() {
    // `action` throws a `string` the inner `catch (error: Error)` does not
    // handle: the inner `finally` runs and the outer `catch` receives it.
    let project = CatchProject::new(
        r#"function failText(): void throws string {
    throw "from callback";
}

const run = (action: () => void): void => {
    try {
        action();
    } catch (error: Error) {
        console.log("wrong catch", error.message);
    } finally {
        console.log("inner finally");
    }
};

const main = (): void => {
    try {
        run(failText);
    } catch (error: string) {
        console.log("outer", error);
    }
};
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "inner finally\nouter from callback\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn thrown_strings_object_literals_and_rethrows_keep_their_values() {
    let project = CatchProject::new(
        r#"function failText(): void throws string {
    throw "text failure";
}

function failError(): void throws Error {
    throw { message: "literal failure", code: "ERR_LITERAL" };
}

const main = (): void => {
    try {
        failText();
    } catch (error: string) {
        console.log(error);
    }
    try {
        failError();
    } catch (error) {
        console.log(error.code, error.message);
    }
    try {
        try {
            throw "inner";
        } catch (inner: string) {
            console.log("caught", inner);
            throw "rethrown";
        } finally {
            console.log("inner finally");
        }
    } catch (outer: string) {
        console.log("outer", outer);
    }
};
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "text failure\nERR_LITERAL literal failure\ncaught inner\ninner finally\nouter rethrown\n"
    );
}

#[test]
fn a_value_no_catch_handles_ends_the_program_on_stderr() {
    let project = CatchProject::new(
        r#"function failText(): void throws string {
    throw "from callback";
}

const run = (action: () => void): void => {
    try {
        action();
    } catch (error: Error) {
        console.log("wrong catch", error.message);
    } finally {
        console.log("inner finally");
    }
};

const main = (): void => {
    run(failText);
};
"#,
    );
    let output = project.build_and_run();
    assert!(!output.status.success(), "{output:?}");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "inner finally\n");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("a thrown value reached no `catch` that handles its type"),
        "{stderr}"
    );
}

#[test]
fn an_awaited_union_catch_reads_the_code_of_a_native_rejection() {
    // A native async operation rejects with a code and a message and no value
    // of its own; the union binds the first variant with that shape.
    let project = CatchProject::new(
        r#"import { FsError, readFile } from "tyrus:fs";
import { StreamError } from "tyrus:stream";

const load = async (): Promise<void> => {
    try {
        const text: string = await readFile("missing-file.txt");
        console.log(text);
    } catch (error: FsError | StreamError) {
        console.log(error.code, error.message);
    }
};

const main = async (): Promise<void> => {
    await load();
};
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "ERR_FS_READ_FAILED failed to read file\n"
    );
}

#[test]
fn an_awaited_catch_reads_every_field_of_a_thrown_interface() {
    // The rejection carries the thrown value, so fields beyond `code` and
    // `message` reach the handler, and a union binds the variant thrown.
    let project = CatchProject::new(
        r#"interface WriteError {
    code: string;
    message: string;
    path: string;
}

interface QuotaError {
    code: string;
    message: string;
    limit: i32;
}

async function write(path: string): Promise<void> throws WriteError {
    const failure: WriteError = { code: "ERR_WRITE", message: "disk is full", path: path };
    throw failure;
}

async function store(over: boolean): Promise<void> throws WriteError | QuotaError {
    if (over) {
        const failure: QuotaError = { code: "ERR_QUOTA", message: "quota exceeded", limit: 10 };
        throw failure;
    }
    await write("data.bin");
}

async function main(): Promise<void> {
    try {
        await write("notes.txt");
    } catch (error: WriteError) {
        console.log(error.code, error.path);
    }
    try {
        await store(true);
    } catch (error: WriteError | QuotaError) {
        console.log(error.code, error.message);
    }
}
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "ERR_WRITE notes.txt\nERR_QUOTA quota exceeded\n"
    );
}
