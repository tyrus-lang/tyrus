//! Counting requests against the caller rather than the address.
//!
//! The address is the only thing every request has, and it gets two cases
//! wrong: many callers behind one address share a bucket, and one caller that
//! rotates addresses escapes its own. `rateLimit.key` names the header that
//! identifies the caller instead. Only a real client can show the difference,
//! because both callers here come from the same address.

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
    "description": "http rate limit key test"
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

fn get(port: u16, authorization: Option<&str>) -> Option<u16> {
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let credential = match authorization {
        Some(value) => format!("Authorization: {value}\r\n"),
        None => String::new(),
    };
    stream
        .write_all(
            format!(
                "GET /health HTTP/1.1\r\nHost: localhost\r\n{credential}Connection: close\r\n\r\n"
            )
            .as_bytes(),
        )
        .ok()?;
    let mut raw = String::new();
    stream.read_to_string(&mut raw).ok()?;
    raw.split_whitespace().nth(1).and_then(|c| c.parse().ok())
}

fn wait_until_serving(port: u16, authorization: Option<&str>) -> u16 {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if let Some(status) = get(port, authorization) {
            return status;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the server never answered on port {port}");
}

#[test]
fn a_keyed_route_counts_each_caller_separately_from_one_address() {
    let root = project_root("http-rate-limit-key");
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
        config: {{ rateLimit: {{ max: 2, timeWindow: "1 minute", key: "authorization" }} }},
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

    let mut server = Command::new(root.join("target").join("http-rate-limit-key"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();

    // Two requests spend the whole allowance for this caller, the third is
    // refused. Every request here comes from the same address.
    let first = wait_until_serving(port, Some("Bearer alice"));
    let second = get(port, Some("Bearer alice"));
    let third = get(port, Some("Bearer alice"));
    // A different identity from the same address has its own allowance.
    let other = get(port, Some("Bearer bob"));
    // No credential at all falls back to the address, which has not been
    // counted yet because both requests above were counted by identity.
    let anonymous = get(port, None);

    let _ = server.kill();
    let _ = server.wait();
    let _ = fs::remove_dir_all(&root);

    assert_eq!(first, 200);
    assert_eq!(second, Some(200));
    assert_eq!(third, Some(429), "the caller's own limit was not enforced");
    assert_eq!(
        other,
        Some(200),
        "one caller reaching its limit spent another caller's allowance"
    );
    assert_eq!(
        anonymous,
        Some(200),
        "a request without the header must fall back to its address, not share one bucket with the identities"
    );
}
