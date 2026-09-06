//! Discriminated unions in a response schema.
//!
//! A discriminated union goes out as the object its live variant already is:
//! there is no envelope, and the discriminant field is what tells the reader
//! which variant it got. Reading one back is the other half of the contract and
//! is not implemented, so a request schema still refuses it, with a message
//! that says which half is missing rather than "unsupported".

use std::fs;
use std::io::{Read, Write};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn project_root(name: &str) -> std::path::PathBuf {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("tyrus-{name}-{suffix}"));
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("tyrus.json"),
        format!(
            r#"{{
  "project": {{
    "name": "{name}",
    "version": "0.1.0",
    "authors": [],
    "description": "http union schema test"
  }},
  "dependencies": {{}}
}}
"#
        ),
    )
    .unwrap();
    root
}

fn test_port() -> u16 {
    std::net::TcpListener::bind(("127.0.0.1", 0))
        .expect("the loopback interface always has a free port")
        .local_addr()
        .expect("a bound listener has an address")
        .port()
}

struct ServerProcess(Option<std::process::Child>);

impl Drop for ServerProcess {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn build_server(name: &str, port: u16) -> (std::path::PathBuf, ServerProcess) {
    let root = project_root(name);
    fs::write(
        root.join("src").join("main.tyr"),
        format!(
            r#"
import {{ createRouter, HttpError, HttpReply, HttpRouter, HttpStatus, ServerOptions }} from "tyrus:http";

interface JobResponse {{
    readonly id: i32;
    readonly state: {{ kind: "done"; value: i32 }} | {{ kind: "failed"; reason: string }};
}}

const main = (): void => {{
    const app: HttpRouter = createRouter();
    app.get("/job/done", {{
        response: {{ 200: JobResponse }},
        handler: (request, reply): void => {{
            reply.status(HttpStatus.Ok).send({{ id: 1, state: {{ kind: "done", value: 42 }} }});
        }},
    }});
    app.get("/job/failed", {{
        response: {{ 200: JobResponse }},
        handler: (request, reply): void => {{
            reply.status(HttpStatus.Ok).send({{ id: 2, state: {{ kind: "failed", reason: "timeout" }} }});
        }},
    }});
    try {{
        app.listen({port}, {{ host: "127.0.0.1" }});
    }} catch (error: HttpError) {{
        console.error(`${{error.code}}: ${{error.message}}`);
    }}
}};
"#
        ),
    )
    .unwrap();

    let build = Command::new(env!("CARGO_BIN_EXE_tyrus"))
        .arg("build")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );

    let server = Command::new(root.join("target").join(name))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    (root, ServerProcess(Some(server)))
}

fn get(port: u16, path: &str) -> Option<String> {
    let mut socket = std::net::TcpStream::connect(("127.0.0.1", port)).ok()?;
    socket.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let request = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    socket.write_all(request.as_bytes()).ok()?;
    let mut raw = String::new();
    let _ = socket.read_to_string(&mut raw);
    if raw.is_empty() {
        None
    } else {
        Some(raw)
    }
}

fn wait_until_serving(port: u16) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if let Some(response) = get(port, "/job/done") {
            if response.contains("200") {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the server never answered on port {port}");
}

/// Each variant goes out as its own object, discriminant included.
#[test]
fn each_union_variant_is_written_as_the_object_it_is() {
    let port = test_port();
    let (_root, _server) = build_server("http-union-schema", port);
    wait_until_serving(port);

    let done = get(port, "/job/done").expect("the server answered the first route");
    assert!(
        done.contains(r#""kind": "done""#) && done.contains(r#""value": 42"#),
        "the live variant did not carry its own fields:\n{done}"
    );
    assert!(
        !done.contains("reason"),
        "a field of the variant that is not live leaked into the response:\n{done}"
    );

    let failed = get(port, "/job/failed").expect("the server answered the second route");
    assert!(
        failed.contains(r#""kind": "failed""#) && failed.contains(r#""reason": "timeout""#),
        "the second variant did not carry its own fields:\n{failed}"
    );
    assert!(
        !failed.contains("value"),
        "a field of the variant that is not live leaked into the response:\n{failed}"
    );
}

/// The other half of the contract is missing, and the refusal says so.
#[test]
fn a_request_schema_still_refuses_a_union_and_says_which_half_is_missing() {
    let root = project_root("http-union-request");
    fs::write(
        root.join("src").join("main.tyr"),
        r#"
import { createRouter, HttpRouter, HttpStatus } from "tyrus:http";

interface JobBody {
    readonly state: { kind: "done"; value: i32 } | { kind: "failed"; reason: string };
}

const main = (): void => {
    const app: HttpRouter = createRouter();
    app.post("/job", {
        body: JobBody,
        response: { 200: JobBody },
        handler: (request, reply): void => {
            reply.status(HttpStatus.Ok).send({ state: request.body.state });
        },
    });
};
"#,
    )
    .unwrap();

    let build = Command::new(env!("CARGO_BIN_EXE_tyrus"))
        .arg("build")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!build.status.success(), "the build should have failed");
    let stderr = String::from_utf8_lossy(&build.stderr);
    assert!(
        stderr.contains("cannot read one back yet"),
        "the refusal does not say which half is missing:\n{stderr}"
    );
    let _ = fs::remove_dir_all(&root);
}
