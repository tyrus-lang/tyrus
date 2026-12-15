//! Programs `tyrus check` accepts must also build.
//!
//! Every case here passed the checker and then failed in code generation:
//! with a misleading message, with invalid LLVM IR, or with a compiler panic.
//! The web cases come from building a real `tyrus:web` application.

use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

/// Tells this binary's scratch projects apart. The process id and this counter
/// make each name unique; the timestamp keeps a directory left behind by a
/// crashed run, under a reused process id, from being adopted as ours.
static PROJECT_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct ProjectRoot {
    path: PathBuf,
    keep_on_drop: bool,
}

impl Deref for ProjectRoot {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.path
    }
}

impl Drop for ProjectRoot {
    fn drop(&mut self) {
        if !self.keep_on_drop {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

fn project(name: &str, target: &str, source: &str) -> ProjectRoot {
    let suffix = format!(
        "{}-{}-{}",
        std::process::id(),
        PROJECT_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let root = ProjectRoot {
        path: std::env::temp_dir().join(format!("tyrus-{name}-{suffix}")),
        keep_on_drop: false,
    };
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("tyrus.json"),
        format!(
            r##"{{ "project": {{ "name": "{name}", "version": "0.1.0", "target": "{target}" }} }}
"##
        ),
    )
    .unwrap();
    fs::write(root.join("src/main.tyr"), source).unwrap();
    root
}

fn tyrus(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tyrus"))
        .args(args)
        .current_dir(root)
        .output()
        .unwrap()
}

fn describe(output: &Output) -> String {
    format!(
        "status {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// Checks and builds the project, asserting both succeed.
fn check_and_build(root: &mut ProjectRoot) {
    let check = tyrus(root, &["check"]);
    if !check.status.success() {
        root.keep_on_drop = true;
    }
    assert!(check.status.success(), "check failed: {}", describe(&check));
    let build = tyrus(root, &["build"]);
    if !build.status.success() {
        root.keep_on_drop = true;
    }
    assert!(
        build.status.success(),
        "`tyrus check` accepted a program the build rejected (project retained at {}): {}",
        root.display(),
        describe(&build)
    );
}

fn run_program(name: &str, source: &str) -> String {
    let mut root = project(name, "script", source);
    check_and_build(&mut root);
    let output = Command::new(root.join("target/debug").join(name))
        .output()
        .unwrap();
    if !output.status.success() {
        root.keep_on_drop = true;
    }
    assert!(
        output.status.success(),
        "program failed: {}",
        describe(&output)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn build_web(name: &str, source: &str) {
    let mut root = project(name, "web", source);
    check_and_build(&mut root);
}

#[test]
fn top_level_code_after_main_runs_before_main() {
    let output = run_program(
        "top-level-after-main",
        r##"print("first");
const main = () => {
    print(GREETING);
};
const GREETING: string = "hello";
print("second");
"##,
    );
    assert_eq!(output, "first\nsecond\nhello\n");
}

#[test]
fn top_level_constants_after_an_async_main_are_initialized() {
    let output = run_program(
        "top-level-after-async-main",
        r##"const main = async (): Promise<void> => {
    print(`${APP_JS} ${APP_CSS.length}`);
};
export const APP_JS: string = "console.log(1)";
export const APP_CSS: string = `body { color: red; }`;
"##,
    );
    assert_eq!(output, "console.log(1) 20\n");
}

#[test]
fn a_top_level_main_call_is_a_check_error() {
    let mut root = project(
        "top-level-main-call",
        "script",
        r##"const main = () => {
    print("a");
};
main();
"##,
    );
    let check = tyrus(&root, &["check"]);
    if check.status.success() {
        root.keep_on_drop = true;
    }
    assert!(!check.status.success(), "{}", describe(&check));
    let stderr = String::from_utf8_lossy(&check.stderr);
    assert!(stderr.contains("error[E3314]"), "{stderr}");
    assert!(
        stderr.contains("help: remove the top-level `main()` call"),
        "{stderr}"
    );
}

#[test]
fn top_level_destructured_bindings_are_module_globals() {
    let output = run_program(
        "top-level-destructure",
        r##"interface Point { x: i32; label: string; }
let [first, second] = [1, 2];
const [label, count] = makePair();
let [w1, w2] = [word(1), word(2)];
const { x } = origin();
const makePair = (): [string, i32] => {
    return [`pair ${first}`, 7];
};
const word = (n: i32): string => {
    return `word ${n}`;
};
const origin = (): Point => {
    return { x: 3, label: `p${1}` };
};
const show = (): void => {
    print(first + second);
    print(`${label} ${count}`);
    print(`${w1} ${w2} ${x}`);
};
const main = () => {
    show();
};
"##,
    );
    assert_eq!(output, "3\npair 1 7\nword 1 word 2 3\n");
}

#[test]
fn destructured_bindings_outlive_the_temporary_they_came_from() {
    let output = run_program(
        "destructure-temporary",
        r##"interface Point { x: i32; label: string; }
const word = (n: i32): string => {
    return `word ${n}`;
};
const origin = (): Point => {
    return { x: 3, label: `p${1}` };
};
const main = () => {
    let [a, b] = [word(1), word(2)];
    const { x, label } = origin();
    print("one");
    print("two");
    const other: string = word(9);
    print(`${a} ${b} ${x} ${label} ${other}`);
};
"##,
    );
    assert_eq!(output, "one\ntwo\nword 1 word 2 3 p1 word 9\n");
}

#[test]
fn a_function_typed_field_adapts_literal_arguments_to_its_parameters() {
    let output = run_program(
        "function-field-literals",
        r##"interface Ctx { set: (value: i64) => void; label: (text: string?, scale: f64) => void; }
const apply = (ctx: Ctx): void => {
    ctx.set(0);
    ctx.set(7);
    ctx.label("x", 1.5);
};
const main = () => {
    const show = (value: i64): void => {
        print(value);
    };
    const label = (text: string?, scale: f64): void => {
        print(`${text ?? "none"} ${scale}`);
    };
    apply({ set: show, label: label });
};
"##,
    );
    assert_eq!(output, "0\n7\nx 1.5\n");
}

#[test]
fn an_async_closure_can_capture_a_string_array() {
    let output = run_program(
        "async-closure-string-array",
        r##"const tick = async (): Promise<i32> => {
    return 1;
};
const run = (items: string[]): Promise<void> => {
    const load = async (): Promise<void> => {
        const n: i32 = await tick();
        const names: string[] = items.map((item: string): string => `${item}${n}`);
        print(names.join(","));
    };
    return load();
};
const main = async (): Promise<void> => {
    const items: string[] = [`a${1}`, "b"];
    await run(items);
};
"##,
    );
    assert_eq!(output, "a11,b1\n");
}

#[test]
fn web_module_level_signals_can_be_set_from_async_functions() {
    build_web(
        "web-module-signals",
        r##"import { fetchJson, mount, signal } from "tyrus:web";
interface Data { id: i64; }
let [message, setMessage] = signal<string>("");
const load = async (): Promise<void> => {
    const data: Data = await fetchJson<Data>("/api") onfail {
        setMessage("failed");
        return;
    };
    setMessage(`${data.id}`);
};
export const App = () => {
    return (<main onClick={() => load()}>{message}</main>);
};
const main = () => {
    mount("#app", <App />);
};
"##,
    );
}

#[test]
fn web_component_async_closures_can_call_signal_setters() {
    build_web(
        "web-component-setters",
        r##"import { fetchJson, mount, onMount, signal } from "tyrus:web";
interface Data { id: i64; }
export const App = () => {
    let [message, setMessage] = signal<string>("");
    let [items, setItems] = signal<string[]>(["a", "b"]);
    const load = async (): Promise<void> => {
        const data: Data = await fetchJson<Data>("/api") onfail {
            setMessage("failed");
            return;
        };
        const names: string[] = items.map((item: string): string => `${item}${data.id}`);
        setItems(names);
        setMessage(`${data.id}`);
    };
    onMount(async () => {
        await load();
    });
    return (<main onClick={() => load()}>{message}</main>);
};
const main = () => {
    mount("#app", <App />);
};
"##,
    );
}

#[test]
fn web_search_param_coalesces_to_a_default() {
    build_web(
        "web-search-param",
        r##"import { getSearchParam, getStorageItem, mount } from "tyrus:web";
const token = (): string => {
    const stored: string = getStorageItem("token") ?? "";
    return getSearchParam("b") ?? stored;
};
export const App = () => {
    return (<main>{token()}</main>);
};
const main = () => {
    mount("#app", <App />);
};
"##,
    );
}

#[test]
fn web_json_requests_accept_object_literal_bodies() {
    build_web(
        "web-json-object-bodies",
        r##"import { mount, patchJson, postJson } from "tyrus:web";
interface Created { id: i64; }
const label = (): string => {
    return "l";
};
const create = async (title: string): Promise<void> => {
    const created: Created = await postJson<Created>("/api", { title: title, tags: [{ name: label() }], nested: { count: 2 } }) onfail {
        return;
    };
    const patched: Created = await patchJson<Created>("/api/1", { title: `${title}!` }) onfail {
        return;
    };
    print(created.id + patched.id);
};
export const App = () => {
    return (<main onClick={() => create("x")}>hi</main>);
};
const main = () => {
    mount("#app", <App />);
};
"##,
    );
}

#[test]
fn web_i64_signals_accept_integer_literals() {
    build_web(
        "web-i64-signals",
        r##"import { mount, signal } from "tyrus:web";
interface Ctx { dragged: i64; setDragged: (value: i64) => void; }
const reset = (ctx: Ctx): void => {
    ctx.setDragged(0);
};
export const App = () => {
    let [dragged, setDragged] = signal<i64>(0);
    const ctx = (): Ctx => {
        return { dragged: dragged, setDragged: setDragged };
    };
    return (<main onClick={() => reset(ctx())} onDrop={() => setDragged(0)}>{dragged}</main>);
};
const main = () => {
    mount("#app", <App />);
};
"##,
    );
}

#[test]
fn web_router_views_are_typed() {
    build_web(
        "web-router-views",
        r##"import { LocationInfo, location, mount, params, Route, RouteProps, Router } from "tyrus:web";
const Board = (props: RouteProps) => {
    const routeParams = params();
    const id: string = routeParams["id"] ?? "none";
    const fromProps: string = props.params?.get("id") ?? "none";
    return (<main>{id} {fromProps}</main>);
};
export const App = () => {
    const current: LocationInfo = location();
    return (<div><p>{current.pathname} {current.search()} {current.hash()}</p><Router><Route path="/b/:id" component={Board} /></Router></div>);
};
const main = () => {
    mount("#app", <App />);
};
"##,
    );
}

#[test]
fn web_drag_and_mouse_events_expose_typed_methods() {
    build_web(
        "web-typed-drag-events",
        r##"import { DataTransfer, DragEvent, MouseEvent, mount } from "tyrus:web";
export const App = () => {
    const click = (event: MouseEvent): void => {
        event.preventDefault();
        print(event.clientX);
    };
    const start = (event: DragEvent): void => {
        let transfer: DataTransfer = event.dataTransfer;
        transfer.setData("text/plain", "card-1");
        transfer.effectAllowed = "move";
    };
    const over = (event: DragEvent): void => {
        event.preventDefault();
        event.stopPropagation();
        let transfer: DataTransfer = event.dataTransfer;
        transfer.dropEffect = "move";
    };
    const drop = (event: DragEvent): void => {
        event.preventDefault();
        const transfer: DataTransfer = event.dataTransfer;
        const id: string = transfer.getData("text/plain");
        print(`${id} ${transfer.types.length}`);
    };
    return (<main onClick={click} onDragStart={start} onDragOver={over} onDrop={drop}>x</main>);
};
const main = () => {
    mount("#app", <App />);
};
"##,
    );
}

#[test]
fn http_handlers_declared_beside_their_route_are_typed_by_it() {
    let mut root = project(
        "http-local-inferred-handler",
        "api",
        r#"import { createRouter, HttpRouter, HttpServer, HttpStatus } from "tyrus:http";

interface UserParams {
    id: string;
}

interface UserResponse {
    id: string;
}

const getUser = async (req, res) => {
    res.status(HttpStatus.Ok).send({ id: req.params.id });
};

const app: HttpRouter = createRouter();

app.get("/users/:id", {
    params: UserParams,
    response: { 200: UserResponse },
    handler: getUser,
});

const main = async (): Promise<void> => {
    const server: HttpServer = app.listen(0) onfail {
        printError(`${server.code}: ${server.message}`);
        process.exit(1);
    };
};
"#,
    );
    check_and_build(&mut root);
}
