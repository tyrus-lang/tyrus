//! What happens when a handler produces a response its own route does not allow.
//!
//! Reaching this at all takes a specific shape: field decorations are enforced
//! where an object is built, so an invalid one normally cannot be held in the
//! first place. A *mutable* decorated field assigned after construction is the
//! gap, and it is what makes the response check a live defence rather than a
//! second opinion that never disagrees.
//!
//! The split this pins down is who hears about it. The client caused nothing
//! and can fix nothing, and the field names describe the server's own schema,
//! so it gets a generic `500`. The operator gets the field and the rule.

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
    "description": "http response schema test"
  }},
  "dependencies": {{}}
}}
"#
        ),
    )
    .unwrap();
    root
}

/// A port the operating system confirmed is free. See the note in
/// `http_server_lifecycle.rs`.
fn test_port() -> u16 {
    std::net::TcpListener::bind(("127.0.0.1", 0))
        .expect("the loopback interface always has a free port")
        .local_addr()
        .expect("a bound listener has an address")
        .port()
}

fn get(port: u16) -> Option<String> {
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .ok()?;
    let mut raw = String::new();
    stream.read_to_string(&mut raw).ok()?;
    Some(raw)
}

fn wait_for_answer(port: u16) -> String {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if let Some(raw) = get(port) {
            if !raw.is_empty() {
                return raw;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the server never answered on port {port}");
}

#[test]
fn a_response_that_breaks_its_schema_tells_the_client_nothing_and_the_operator_everything() {
    let name = "http-response-schema";
    let root = project_root(name);
    let port = test_port();
    fs::write(
        root.join("src").join("main.tyr"),
        format!(
            r#"
import {{ createRouter, HttpError, HttpReply, HttpRouter, HttpStatus, ServerOptions }} from "tyrus:http";

interface Health {{
    @minLength(5)
    name: string;
}}

const main = (): void => {{
    const app: HttpRouter = createRouter();
    app.get("/health", {{
        response: {{ 200: Health }},
        handler: (request, reply): void => {{
            // Built valid, so the construction check passes, then assigned a
            // value the rule refuses. Assignment does not re-run decorations,
            // which is exactly why the response check has to exist.
            let value: Health = {{ name: "valid-name" }};
            value.name = "ab";
            reply.status(HttpStatus.Ok).send(value);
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

    let mut server = Command::new(root.join("target").join(name))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();

    let raw = wait_for_answer(port);

    let _ = server.kill();
    let _ = server.wait();
    let mut diagnostics = String::new();
    if let Some(stderr) = server.stderr.as_mut() {
        let _ = stderr.read_to_string(&mut diagnostics);
    }
    let _ = fs::remove_dir_all(&root);

    // The client is told a server error happened, and nothing else.
    assert!(
        raw.contains("500"),
        "a response that breaks its own schema was served:\n{raw}"
    );
    assert!(
        raw.contains("internal_server_error"),
        "a server-side failure was reported to the client as the client's fault:\n{raw}"
    );
    assert!(
        !raw.contains("issues"),
        "the client received the server's issue list:\n{raw}"
    );
    assert!(
        !raw.contains("minLength") && !raw.contains("name"),
        "the server's own schema leaked to the client:\n{raw}"
    );

    // The operator is told which field failed which rule.
    assert!(
        diagnostics.contains("does not match its declared schema"),
        "nothing was written to stderr for a response the server could not produce:\n{diagnostics}"
    );
    assert!(
        diagnostics.contains("name") && diagnostics.contains("@minLength(5)"),
        "stderr did not name the field and the rule that failed:\n{diagnostics}"
    );
}
