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

const run = (action: () => void throws string): void throws string => {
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
fn an_awaited_union_catch_takes_the_variant_the_rejection_code_names() {
    // `StreamError` comes first, and still the fs rejection binds `FsError`:
    // its code names the module it came from.
    let project = CatchProject::new(
        r#"import { FsError, readFile } from "tyrus:fs";
import { StreamError } from "tyrus:stream";

const load = async (): Promise<void> => {
    try {
        const text: string = await readFile("missing-file.txt");
        console.log(text);
    } catch (error: StreamError | FsError) {
        if (error is FsError) {
            console.log("fs", error.code);
        } else {
            console.log("stream", error.code);
        }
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
        "fs ERR_FS_READ_FAILED\n"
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

#[test]
fn an_outer_catch_handles_what_an_inner_catch_does_not_name() {
    let project = CatchProject::new(
        r#"interface ReadError { code: string; message: string; }
interface WriteError { code: string; message: string; }

function write(): i32 throws WriteError {
    const failure: WriteError = { code: "ERR_WRITE", message: "cannot write" };
    throw failure;
}

const main = (): void => {
    try {
        try {
            console.log(write());
        } catch (error: ReadError) {
            console.log("read", error.code);
        } finally {
            console.log("inner finally");
        }
    } catch (error: WriteError) {
        console.log("write", error.code);
    }
    try {
        try {
            throw { code: "ERR_THROWN", message: "thrown" };
        } catch (error: string) {
            console.log("string", error);
        }
    } catch (error: WriteError) {
        console.log("thrown", error.code);
    }
};
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "inner finally\nwrite ERR_WRITE\nthrown ERR_THROWN\n"
    );
}

#[test]
fn a_catch_without_an_annotation_takes_native_errors_and_error_subtypes() {
    let project = CatchProject::new(
        r#"import { readFileSync } from "tyrus:fs";

interface WriteError extends Error {
    path: string;
}

function write(): void throws WriteError {
    const failure: WriteError = { message: "disk is full", code: "ERR_WRITE", path: "a.txt" };
    throw failure;
}

const main = (): void => {
    try {
        const text: string = readFileSync("missing-file.txt");
        console.log(text);
    } catch (error) {
        console.log(error.code, error.message);
    }
    try {
        write();
    } catch (error) {
        console.log(error.code, error.message);
    }
};
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "ERR_FS_READ_FAILED failed to read file\nERR_WRITE disk is full\n"
    );
}

#[test]
fn is_narrows_a_union_catch_binding_to_the_variant_that_was_thrown() {
    // `is` compares the variant tag, and the branch reads the fields only that
    // variant has. It used to stop the compiler with a panic in `emit_is`.
    let project = CatchProject::new(
        r#"interface ReadError {
    code: string;
    message: string;
}

interface ParseError {
    code: string;
    message: string;
    line: i32;
}

function parse(): void throws ParseError {
    const failure: ParseError = { code: "ERR_PARSE", message: "bad token", line: 7 };
    throw failure;
}

const main = (): void => {
    try {
        parse();
    } catch (error: ReadError | ParseError) {
        console.log(error.code);
        if (error is ParseError) {
            console.log("parse at", error.line);
        } else {
            console.log("read", error.message);
        }
        if (error not is ParseError) {
            console.log("unreachable");
        }
    }
};
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "ERR_PARSE\nparse at 7\n"
    );
}

#[test]
fn is_on_a_caught_error_reads_the_subtype_that_was_thrown() {
    let project = CatchProject::new(
        r#"import { FsError, readFileSync } from "tyrus:fs";

interface WriteError extends Error {
    path: string;
}

function write(): void throws WriteError {
    const failure: WriteError = { message: "disk is full", code: "ERR_WRITE", path: "a.txt" };
    throw failure;
}

const main = (): void => {
    try {
        write();
    } catch (error) {
        if (error is WriteError) {
            console.log("write", error.path);
        } else {
            console.log("other", error.code);
        }
    }
    try {
        const text: string = readFileSync("missing-file.txt");
        console.log(text);
    } catch (error) {
        if (error is WriteError) {
            console.log("write", error.path);
        } else if (error is FsError) {
            console.log("fs", error.code);
        }
    }
};
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "write a.txt\nfs ERR_FS_READ_FAILED\n"
    );
}

#[test]
fn a_rejected_error_keeps_its_code_for_the_awaiting_catch() {
    let project = CatchProject::new(
        r#"async function main(): Promise<void> {
    try {
        const failure: Error = { message: "rejected on purpose", code: "ERR_REJECTED" };
        await Promise.reject(failure);
    } catch (error) {
        console.log(error.code, error.message);
    }
}
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "ERR_REJECTED rejected on purpose\n"
    );
}

#[test]
fn an_awaiting_catch_does_not_run_for_a_rejection_of_another_type() {
    // `copy` declares `throws ReadError | WriteError`, so its `catch (error:
    // ReadError)` compiles; the `WriteError` it receives fails `copy` instead of
    // running that handler, and the caller's `catch` reads it whole.
    let project = CatchProject::new(
        r#"interface ReadError {
    code: string;
    message: string;
    path: string;
}

interface WriteError {
    code: string;
    message: string;
    path: string;
}

async function write(): Promise<void> throws WriteError {
    const failure: WriteError = { code: "ERR_WRITE", message: "disk is full", path: "b.txt" };
    throw failure;
}

async function copy(): Promise<void> throws ReadError | WriteError {
    try {
        await write();
    } catch (error: ReadError) {
        console.log("wrong catch", error.code);
    }
    console.log("after try");
}

async function main(): Promise<void> {
    try {
        await copy();
    } catch (error: ReadError | WriteError) {
        if (error is WriteError) {
            console.log("caller", error.code, error.path);
        }
    }
}
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "caller ERR_WRITE b.txt\n"
    );
}

#[test]
fn is_on_an_error_caught_from_an_awaited_rejection_reads_the_subtype() {
    let project = CatchProject::new(
        r#"import { FsError, readFile } from "tyrus:fs";

interface WriteError extends Error {
    path: string;
}

async function write(): Promise<void> throws WriteError {
    const failure: WriteError = { message: "disk is full", code: "ERR_WRITE", path: "a.txt" };
    throw failure;
}

async function main(): Promise<void> {
    try {
        await write();
    } catch (error) {
        console.log(error.code, error.message);
        if (error is WriteError) {
            console.log("write", error.path);
        }
    }
    try {
        const text: string = await readFile("missing-file.txt");
        console.log(text);
    } catch (error) {
        if (error is WriteError) {
            console.log("write", error.path);
        } else if (error is FsError) {
            console.log("fs", error.code);
        }
    }
}
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "ERR_WRITE disk is full\nwrite a.txt\nfs ERR_FS_READ_FAILED\n"
    );
}

#[test]
fn a_rejection_passed_on_by_an_awaiting_catch_runs_its_finally_first() {
    let project = CatchProject::new(
        r#"interface ReadError {
    code: string;
    message: string;
    path: string;
}

interface WriteError {
    code: string;
    message: string;
    path: string;
}

async function write(): Promise<void> throws WriteError {
    const failure: WriteError = { code: "ERR_WRITE", message: "disk is full", path: "b.txt" };
    throw failure;
}

async function copy(): Promise<void> throws ReadError | WriteError {
    try {
        await write();
    } catch (error: ReadError) {
        console.log("wrong catch", error.code);
    } finally {
        console.log("copy finally");
    }
    console.log("after try");
}

async function main(): Promise<void> {
    try {
        await copy();
    } catch (error: ReadError | WriteError) {
        if (error is WriteError) {
            console.log("caller", error.code, error.path);
        }
    }
}
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "copy finally\ncaller ERR_WRITE b.txt\n"
    );
}

#[test]
fn is_reads_the_subtype_in_a_catch_that_awaits() {
    // Both handlers suspend before `is`: the kept subtype lives in the async
    // frame, whether it came from a rejection or from a synchronous throw.
    let project = CatchProject::new(
        r#"import { FsError, readFileSync } from "tyrus:fs";

interface WriteError extends Error {
    path: string;
}

async function write(): Promise<void> throws WriteError {
    const failure: WriteError = { message: "disk is full", code: "ERR_WRITE", path: "a.txt" };
    throw failure;
}

async function pause(): Promise<void> {}

async function main(): Promise<void> {
    try {
        await write();
    } catch (error) {
        await pause();
        if (error is WriteError) {
            console.log("after await", error.path);
        }
    }
    try {
        const text: string = readFileSync("missing-file.txt");
        console.log(text);
    } catch (error) {
        await pause();
        if (error is FsError) {
            console.log("sync then await", error.code);
        }
    }
}
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "after await a.txt\nsync then await ERR_FS_READ_FAILED\n"
    );
}

#[test]
fn a_rejection_an_inner_catch_does_not_name_reaches_the_outer_try_of_the_same_function() {
    // The inner `catch` names `ReadError`: its `finally` runs, then the outer
    // `catch` of the same function handles the `WriteError`, the way it would
    // handle a synchronous throw.
    let project = CatchProject::new(
        r#"interface ReadError {
    code: string;
    message: string;
}

interface WriteError {
    code: string;
    message: string;
    path: string;
}

async function write(): Promise<void> throws WriteError {
    const failure: WriteError = { code: "ERR_WRITE", message: "disk is full", path: "b.txt" };
    throw failure;
}

async function copy(): Promise<void> {
    try {
        try {
            await write();
        } catch (error: ReadError) {
            console.log("wrong catch", error.code);
        } finally {
            console.log("inner finally");
        }
        console.log("after inner try");
    } catch (error: WriteError) {
        console.log("outer", error.code, error.path);
    } finally {
        console.log("outer finally");
    }
    console.log("after outer try");
}

async function main(): Promise<void> {
    await copy();
}
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "inner finally\nouter ERR_WRITE b.txt\nouter finally\nafter outer try\n"
    );
}

const NESTED_ERRORS: &str = r#"interface ReadError {
    code: string;
    message: string;
}

interface WriteError {
    code: string;
    message: string;
}

async function pause(): Promise<void> {}

async function read(): Promise<void> throws ReadError {
    const failure: ReadError = { code: "ERR_READ", message: "no such file" };
    throw failure;
}

async function write(): Promise<void> throws WriteError {
    const failure: WriteError = { code: "ERR_WRITE", message: "disk is full" };
    throw failure;
}
"#;

#[test]
fn a_rejection_passed_on_runs_a_finally_that_awaits_before_leaving_the_function() {
    let project = CatchProject::new(&format!(
        r#"{NESTED_ERRORS}
async function copy(): Promise<void> throws WriteError {{
    try {{
        await write();
    }} catch (error: ReadError) {{
        console.log("wrong catch", error.code);
    }} finally {{
        await pause();
        console.log("finally after await");
    }}
    console.log("after try");
}}

async function main(): Promise<void> {{
    try {{
        await copy();
    }} catch (error: WriteError) {{
        console.log("caller", error.code);
    }}
}}
"#
    ));
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "finally after await\ncaller ERR_WRITE\n"
    );
}

#[test]
fn a_rejection_passed_on_through_a_finally_that_awaits_reaches_the_outer_try() {
    let project = CatchProject::new(&format!(
        r#"{NESTED_ERRORS}
async function copy(): Promise<void> {{
    try {{
        try {{
            await write();
        }} catch (error: ReadError) {{
            console.log("wrong catch", error.code);
        }} finally {{
            await pause();
            console.log("inner finally");
        }}
        console.log("after inner try");
    }} catch (error: WriteError) {{
        console.log("outer", error.code);
    }}
    console.log("after outer try");
}}

async function main(): Promise<void> {{
    await copy();
}}
"#
    ));
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "inner finally\nouter ERR_WRITE\nafter outer try\n"
    );
}

#[test]
fn a_rejection_inside_an_awaiting_catch_reaches_the_outer_try() {
    let project = CatchProject::new(&format!(
        r#"{NESTED_ERRORS}
async function copy(): Promise<void> {{
    try {{
        try {{
            await read();
        }} catch (error: ReadError) {{
            console.log("inner", error.code);
            await write();
            console.log("not reached");
        }}
        console.log("after inner try");
    }} catch (error: WriteError) {{
        console.log("outer", error.code);
    }}
    console.log("after outer try");
}}

async function main(): Promise<void> {{
    await copy();
}}
"#
    ));
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "inner ERR_READ\nouter ERR_WRITE\nafter outer try\n"
    );
}

#[test]
fn a_rejection_inside_an_awaiting_finally_reaches_the_outer_try() {
    let project = CatchProject::new(&format!(
        r#"{NESTED_ERRORS}
async function copy(): Promise<void> {{
    try {{
        try {{
            await pause();
            console.log("inner body");
        }} catch (error: ReadError) {{
            console.log("wrong catch", error.code);
        }} finally {{
            await write();
            console.log("not reached");
        }}
        console.log("after inner try");
    }} catch (error: WriteError) {{
        console.log("outer", error.code);
    }}
    console.log("after outer try");
}}

async function main(): Promise<void> {{
    await copy();
}}
"#
    ));
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "inner body\nouter ERR_WRITE\nafter outer try\n"
    );
}

#[test]
fn a_synchronous_throw_passed_on_in_an_async_function_reaches_the_awaiting_catch_whole() {
    // `writeNow` throws synchronously inside a suspending `try` whose `catch`
    // names another type: the value leaves `copy` as its rejection, with every
    // field, the way a `throw` with no `catch` around it would.
    let project = CatchProject::new(
        r#"interface ReadError {
    code: string;
    message: string;
}

interface WriteError {
    code: string;
    message: string;
    path: string;
}

async function pause(): Promise<void> {}

function writeNow(): void throws WriteError {
    const failure: WriteError = { code: "ERR_WRITE", message: "disk is full", path: "c.txt" };
    throw failure;
}

async function copy(): Promise<void> throws WriteError {
    try {
        writeNow();
        await pause();
    } catch (error: ReadError) {
        console.log("wrong catch", error.code);
    }
    console.log("after try");
}

async function main(): Promise<void> {
    try {
        await copy();
    } catch (error: WriteError) {
        console.log("caller", error.code, error.path);
    }
}
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "caller ERR_WRITE c.txt\n"
    );
}

#[test]
fn is_names_a_module_error_through_an_import_alias() {
    let project = CatchProject::new(
        r#"import { FsError as FileError, readFileSync } from "tyrus:fs";

const main = (): void => {
    try {
        const text: string = readFileSync("missing-file.txt");
        console.log(text);
    } catch (error) {
        if (error is FileError) {
            console.log("file", error.code);
        } else {
            console.log("other", error.code);
        }
    }
};
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "file ERR_FS_READ_FAILED\n"
    );
}

#[test]
fn is_on_a_caught_error_works_inside_a_generic_function() {
    let project = CatchProject::new(
        r#"import { FsError, readFileSync } from "tyrus:fs";

function readOr<T>(fallback: T, path: string): T {
    try {
        const text: string = readFileSync(path);
        console.log(text);
    } catch (error) {
        if (error is FsError) {
            console.log("fs", error.code);
        }
    }
    return fallback;
}

const main = (): void => {
    const count: i32 = readOr<i32>(7, "missing-file.txt");
    const label: string = readOr<string>("none", "missing-file.txt");
    console.log(count, label);
};
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "fs ERR_FS_READ_FAILED\nfs ERR_FS_READ_FAILED\n7 none\n"
    );
}

#[test]
fn typeof_still_tells_a_string_apart_in_a_caught_union() {
    // Typed dispatch reads the tag for `is`; `typeof` keeps answering the
    // general category of the value, as it did before.
    let project = CatchProject::new(
        r#"import { FsError, readFileSync } from "tyrus:fs";

function fail(useText: boolean): void throws string | FsError {
    if (useText) {
        throw "plain text";
    }
    const text: string = readFileSync("missing-file.txt");
    console.log(text);
}

const report = (useText: boolean): void => {
    try {
        fail(useText);
    } catch (error: string | FsError) {
        if (typeof error === "string") {
            console.log("text", error);
        } else {
            console.log("fs", error.code);
        }
    }
};

const main = (): void => {
    report(true);
    report(false);
};
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "text plain text\nfs ERR_FS_READ_FAILED\n"
    );
}

#[test]
fn every_native_module_error_is_an_error_that_is_can_name() {
    // One synchronous failure per module, each caught by `catch (error)`: the
    // tag tells `is` which module error arrived, and the code keeps the
    // module's prefix.
    let project = CatchProject::new(
        r#"import { AlgorithmError, bellmanFord } from "tyrus:algorithm";
import { EncodingError, utf8 } from "tyrus:encoding";
import { MemoryError, zeroize } from "tyrus:memory";
import { OsError, trash } from "tyrus:os";
import { ProcessError, exec } from "tyrus:process";
import { TemporalError, zonedDateTimeFrom } from "tyrus:temporal";

function checkEncoding(): void {
    try {
        const invalid: u8[] = [255];
        console.log(utf8.decode(invalid));
    } catch (error) {
        console.log("encoding", error is EncodingError, error.code.startsWith("ERR_ENCODING_"));
    }
}

function checkMemory(): void {
    try {
        const literal = "api-key";
        zeroize(literal);
    } catch (error) {
        console.log("memory", error is MemoryError, error.code.startsWith("ERR_MEMORY_"));
    }
}

function checkAlgorithm(): void {
    try {
        const graph: [usize, i32][][] = [[[1, 1]], [[0, -3]]];
        const result = bellmanFord(graph, 0);
        console.log(result[0]);
    } catch (error) {
        console.log("algorithm", error is AlgorithmError, error.code.startsWith("ERR_ALGORITHM_"));
    }
}

function checkProcess(): void {
    try {
        exec("tyrus-program-that-does-not-exist");
    } catch (error) {
        console.log("process", error is ProcessError, error.code.startsWith("ERR_PROCESS_"));
    }
}

function checkOs(): void {
    try {
        trash("./tyrus-file-that-does-not-exist.txt");
    } catch (error) {
        console.log("os", error is OsError, error.code.startsWith("ERR_OS_"));
    }
}

function checkTemporal(): void {
    try {
        zonedDateTimeFrom("not-a-date");
    } catch (error) {
        console.log("temporal", error is TemporalError, error.code.startsWith("ERR_TEMPORAL_"));
    }
}

const main = (): void => {
    checkEncoding();
    checkMemory();
    checkAlgorithm();
    checkProcess();
    checkOs();
    checkTemporal();
};
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "encoding true true\nmemory true true\nalgorithm true true\nprocess true true\nos true true\ntemporal true true\n"
    );
}

#[test]
fn an_awaiting_catch_that_cannot_hold_a_native_rejection_passes_it_on() {
    // `Mismatch` is not shaped like a module error, so the `NetError` a refused
    // connection rejects with is not its to take: it leaves `connect`, which
    // declares it, and the caller's `catch` reads its code.
    let project = CatchProject::new(
        r#"import { NetError, tcpConnect } from "tyrus:net";

interface Mismatch {
    code: string;
    detail: string;
}

async function connect(): Promise<void> throws NetError {
    try {
        const stream = await tcpConnect("127.0.0.1:1", 1);
        stream.close();
    } catch (error: Mismatch) {
        console.log("wrong catch", error.code);
    }
}

async function main(): Promise<void> {
    try {
        await connect();
    } catch (error: NetError) {
        console.log("caller", error.code.startsWith("ERR_NET_"));
    }
}
"#,
    );
    let output = project.build_and_run();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "caller true\n");
}
