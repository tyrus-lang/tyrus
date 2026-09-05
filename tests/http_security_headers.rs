//! The response header set `app.securityHeaders()` adds.
//!
//! These headers only matter on responses a browser sees, and they have to
//! reach every response, not only the ones a handler produced: a `404` is as
//! framable as a `200`. Only a real client can show that, because the layer
//! that adds them sits outside the handler.
//!
//! The set is deliberately small. There is no `Content-Security-Policy`, since
//! a generic one either protects nothing or breaks the page, and no
//! `Strict-Transport-Security`, since that is a promise about TLS this server
//! does not yet terminate.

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
    "description": "http security headers test"
  }},
  "dependencies": {{}}
}}
"#
        ),
    )
    .unwrap();
    root
}

/// A port the operating system confirmed is free.
///
/// These test binaries run in parallel, so a fixed or randomly guessed port
/// collides, and the failure is baffling: one test's server answers another
/// test's request, and the assertion reports a body it never asked for. That is
/// exactly how a port picked from the clock landed on a fixed `34_517` here.
/// Binding first and releasing narrows the window to the moment between this
/// call and the server's own bind.
fn test_port() -> u16 {
    std::net::TcpListener::bind(("127.0.0.1", 0))
        .expect("the loopback interface always has a free port")
        .local_addr()
        .expect("a bound listener has an address")
        .port()
}

fn send(port: u16, path: &str) -> Option<String> {
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream
        .write_all(
            format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        )
        .ok()?;
    let mut raw = String::new();
    stream.read_to_string(&mut raw).ok()?;
    Some(raw.to_ascii_lowercase())
}

fn wait_until_serving(port: u16, path: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if let Some(response) = send(port, path) {
            return response;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the server never answered on port {port}");
}

#[test]
fn the_security_header_set_reaches_every_response() {
    let root = project_root("http-security-headers");
    let port = test_port();
    fs::write(
        root.join("src").join("main.tyr"),
        format!(
            r#"
import {{ createRouter, HttpError, HttpReply, HttpRouter, HttpStatus, ServerOptions }} from "tyrus:http";

interface Health {{
    readonly ok: boolean;
}}

const main = (): void => {{
    const app: HttpRouter = createRouter();
    app.securityHeaders();
    app.get("/health", {{
        response: {{ 200: Health }},
        handler: (request, reply): void => {{
            reply.status(HttpStatus.Ok).send({{ ok: true }});
        }},
    }});
    app.get("/own", {{
        response: {{ 200: Health }},
        handler: (request, reply): void => {{
            reply.header("referrer-policy", "origin");
            reply.status(HttpStatus.Ok).send({{ ok: true }});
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

    let mut server = Command::new(root.join("target").join("http-security-headers"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();

    let answered = wait_until_serving(port, "/health");
    // A response the router produced on its own, with no handler involved.
    let missing = send(port, "/nope");
    // A handler that set one of these itself keeps its own value.
    let overridden = send(port, "/own");

    let _ = server.kill();
    let _ = server.wait();
    let _ = fs::remove_dir_all(&root);

    for header in [
        "x-content-type-options: nosniff",
        "referrer-policy: no-referrer",
        "x-frame-options: deny",
        "cross-origin-resource-policy: same-origin",
    ] {
        assert!(
            answered.contains(header),
            "`{header}` is missing from the answered response:\n{answered}"
        );
    }

    let missing = missing.expect("the unmatched route was answered");
    assert!(missing.contains("404"), "unexpected response:\n{missing}");
    assert!(
        missing.contains("x-frame-options: deny"),
        "a response the router produced itself must carry the set too:\n{missing}"
    );

    // Neither a `Content-Security-Policy` this server invented, nor an HSTS
    // promise about TLS it does not terminate.
    assert!(
        !answered.contains("content-security-policy"),
        "the preset must not invent a policy for the application:\n{answered}"
    );
    assert!(
        !answered.contains("strict-transport-security"),
        "HSTS over plain HTTP asks a browser to refuse the only connection that works:\n{answered}"
    );

    let overridden = overridden.expect("the overriding route was answered");
    assert!(
        overridden.contains("referrer-policy: origin"),
        "a handler that set the header itself must keep its own value:\n{overridden}"
    );
    assert!(
        !overridden.contains("referrer-policy: no-referrer"),
        "the preset must not add a second value beside the handler's:\n{overridden}"
    );
}

/// The set is opt-in: a server that never asked for it must not carry it.
///
/// Without this, a preset that was always on would pass every assertion in the
/// test above while quietly making the opt-in meaningless.
#[test]
fn a_server_that_did_not_opt_in_carries_none_of_the_set() {
    let root = project_root("http-no-security-headers");
    let port = test_port();
    fs::write(
        root.join("src").join("main.tyr"),
        format!(
            r#"
import {{ createRouter, HttpError, HttpReply, HttpRouter, HttpStatus, ServerOptions }} from "tyrus:http";

interface Health {{
    readonly ok: boolean;
}}

const main = (): void => {{
    const app: HttpRouter = createRouter();
    app.get("/health", {{
        response: {{ 200: Health }},
        handler: (request, reply): void => {{
            reply.status(HttpStatus.Ok).send({{ ok: true }});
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

    let mut server = Command::new(root.join("target").join("http-no-security-headers"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();

    let answered = wait_until_serving(port, "/health");

    let _ = server.kill();
    let _ = server.wait();
    let _ = fs::remove_dir_all(&root);

    for header in [
        "x-content-type-options",
        "referrer-policy",
        "x-frame-options",
        "cross-origin-resource-policy",
    ] {
        assert!(
            !answered.contains(header),
            "`{header}` was sent by a server that never opted in:\n{answered}"
        );
    }
}
