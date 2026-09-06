//! What `start` and `close` promise, checked against a real client.
//!
//! The unit tests never bind a socket and the semantic tests stop at the type
//! checker, so neither can say whether a closed server actually stops
//! answering, nor whether a request already running when `close` is called is
//! allowed to finish. Both are the point of the handle, so both are checked
//! here through a socket.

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
    "description": "http server lifecycle test"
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

struct Response {
    status: u16,
    body: String,
}

/// Sends one request, retrying only the connect: a server that has not bound
/// yet is the normal state right after spawn, while a refused connection after
/// the close is the result the test is looking for.
fn send_once(port: u16, request: &str, read_timeout: Duration) -> Option<Response> {
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).ok()?;
    stream.set_read_timeout(Some(read_timeout)).unwrap();
    stream.write_all(request.as_bytes()).ok()?;
    let mut raw = String::new();
    stream.read_to_string(&mut raw).ok()?;
    let status = raw
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())?;
    let body = raw
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.trim().to_string())
        .unwrap_or_default();
    Some(Response { status, body })
}

fn wait_until_serving(port: u16, request: &str) -> Response {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if let Some(response) = send_once(port, request, Duration::from_secs(10)) {
            return response;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the server never answered on port {port}");
}

fn get(path: &str) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
}

fn build_project(root: &std::path::Path, source: String) {
    fs::write(root.join("src").join("main.tyr"), source).unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_tyrus"))
        .arg("build")
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
}

#[test]
fn a_started_server_answers_and_a_closed_one_stops_answering() {
    let root = project_root("http-server-lifecycle");
    let port = test_port();
    build_project(
        &root,
        format!(
            r#"
import {{ createRouter, HttpError, HttpReply, HttpRouter, HttpServer, HttpStatus, ServerOptions }} from "tyrus:http";
import {{ sleepAsync }} from "tyrus:task";

interface Health {{
    readonly ok: boolean;
}}

const startServer = (): HttpServer => {{
    const app: HttpRouter = createRouter();
    app.get("/health", {{
        response: {{ 200: Health }},
        handler: (request, reply): void => {{
            reply.status(HttpStatus.Ok).send({{ ok: true }});
        }},
    }});
    try {{
        return app.start({port}, {{ host: "127.0.0.1", shutdownTimeout: "10s" }});
    }} catch (error: HttpError) {{
        console.error(`${{error.code}}: ${{error.message}}`);
        process.exit(1);
    }}
}};

const main = async (): Promise<void> => {{
    const server: HttpServer = startServer();
    console.log("port", server.port());
    await sleepAsync(3000);
    await server.close();
    // Stays alive well past the close, so the test observes a stopped server
    // rather than a stopped process: an exiting program closes its port too,
    // and an earlier version of this test could not tell the two apart.
    await sleepAsync(15000);
}};
"#
        ),
    );

    let mut server = Command::new(root.join("target").join("http-server-lifecycle"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();

    let serving = wait_until_serving(port, &get("/health"));
    assert_eq!(serving.status, 200, "body: {}", serving.body);
    assert_eq!(serving.body, r#"{"ok": true}"#);

    // The program closes six seconds in; past that the port must refuse the
    // connection. Only a refused connect counts: treating any failed exchange
    // as "closed" would let a slow read pass for a stopped server, which is
    // exactly how an earlier version of this test passed against a server that
    // had not stopped at all.
    let deadline = Instant::now() + Duration::from_secs(12);
    let mut refused = false;
    while Instant::now() < deadline {
        match std::net::TcpStream::connect_timeout(
            &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
            Duration::from_secs(1),
        ) {
            Err(error) if error.kind() == std::io::ErrorKind::ConnectionRefused => {
                refused = true;
                break;
            }
            _ => std::thread::sleep(Duration::from_millis(200)),
        }
    }
    // The program must still be running: a refusal observed after it exited
    // would say nothing about `close`.
    let still_running = server.try_wait().unwrap().is_none();
    let _ = server.kill();
    let _ = server.wait();
    let _ = fs::remove_dir_all(&root);
    assert!(
        still_running,
        "the program exited before the port could be observed"
    );
    assert!(refused, "the server kept answering after `close`");
}

#[test]
fn close_waits_for_a_request_that_is_already_running() {
    let root = project_root("http-server-drain");
    let port = test_port();
    build_project(
        &root,
        format!(
            r#"
import {{ createRouter, HttpError, HttpReply, HttpRouter, HttpServer, HttpStatus, ServerOptions }} from "tyrus:http";
import {{ sleepAsync }} from "tyrus:task";

interface Slow {{
    readonly done: boolean;
}}

const startServer = (): HttpServer => {{
    const app: HttpRouter = createRouter();
    app.get("/slow", {{
        response: {{ 200: Slow }},
        handler: async (request, reply): Promise<void> => {{
            await sleepAsync(3000);
            reply.status(HttpStatus.Ok).send({{ done: true }});
        }},
    }});
    app.get("/ready", {{
        response: {{ 200: Slow }},
        handler: (request, reply): void => {{
            reply.status(HttpStatus.Ok).send({{ done: true }});
        }},
    }});
    try {{
        return app.start({port}, {{ host: "127.0.0.1" }});
    }} catch (error: HttpError) {{
        console.error(`${{error.code}}: ${{error.message}}`);
        process.exit(1);
    }}
}};

const main = async (): Promise<void> => {{
    const server: HttpServer = startServer();
    // Short enough that the slow request below is still running when the
    // close arrives: that overlap is the whole point of the test.
    await sleepAsync(1200);
    await server.close();
    // Leaving immediately makes the process lifetime the observable form of
    // "the close resolved": a close that did not wait would exit here with the
    // slow request still open, and the client would see the connection cut.
    process.exit(0);
}};
"#
        ),
    );

    let mut server = Command::new(root.join("target").join("http-server-drain"))
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();

    // Wait for the server to be up using the fast route, so the slow request
    // below is the first thing in flight rather than a connect retry.
    let ready = wait_until_serving(port, &get("/ready"));
    assert_eq!(ready.status, 200);

    // This request is still running when `close` is called at 1.2s. The
    // handler takes three seconds, so a close that waits for it cannot resolve
    // before then, and one that does not resolves right at the signal.
    let slow = send_once(port, &get("/slow"), Duration::from_secs(20));
    let _ = server.kill();
    let _ = server.wait();
    let _ = fs::remove_dir_all(&root);

    let slow = slow.expect("the in-flight request was dropped by the shutdown");
    assert_eq!(slow.status, 200, "body: {}", slow.body);
    assert_eq!(slow.body, r#"{"done": true}"#);
}

#[test]
fn the_shutdown_deadline_bounds_how_long_close_waits() {
    let root = project_root("http-server-deadline");
    let port = test_port();
    build_project(
        &root,
        format!(
            r#"
import {{ createRouter, HttpError, HttpReply, HttpRouter, HttpServer, HttpStatus, ServerOptions }} from "tyrus:http";
import {{ sleepAsync }} from "tyrus:task";

interface Slow {{
    readonly done: boolean;
}}

const startServer = (): HttpServer => {{
    const app: HttpRouter = createRouter();
    app.get("/slow", {{
        response: {{ 200: Slow }},
        handler: async (request, reply): Promise<void> => {{
            await sleepAsync(6000);
            reply.status(HttpStatus.Ok).send({{ done: true }});
        }},
    }});
    app.get("/ready", {{
        response: {{ 200: Slow }},
        handler: (request, reply): void => {{
            reply.status(HttpStatus.Ok).send({{ done: true }});
        }},
    }});
    try {{
        return app.start({port}, {{ host: "127.0.0.1", shutdownTimeout: "1s" }});
    }} catch (error: HttpError) {{
        console.error(`${{error.code}}: ${{error.message}}`);
        process.exit(1);
    }}
}};

const main = async (): Promise<void> => {{
    const server: HttpServer = startServer();
    await sleepAsync(1200);
    await server.close();
    process.exit(0);
}};
"#
        ),
    );

    let mut server = Command::new(root.join("target").join("http-server-deadline"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();

    let ready = wait_until_serving(port, &get("/ready"));
    assert_eq!(ready.status, 200);

    // The handler takes six seconds and the deadline is one, so the close
    // stops waiting around 2.2s in and the program leaves with this request
    // still open. Without the deadline the close would wait it out and the
    // client would be answered.
    let started = Instant::now();
    let slow = send_once(port, &get("/slow"), Duration::from_secs(20));
    let elapsed = started.elapsed();
    let _ = server.kill();
    let _ = server.wait();
    let _ = fs::remove_dir_all(&root);

    assert!(
        slow.is_none(),
        "the deadline did not stop the wait: the request was answered in full"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the connection stayed open for {elapsed:?}, past the deadline"
    );
}

/// Past the deadline the requests still running are ended, not merely stopped
/// being waited for.
///
/// The distinction is invisible in the test above, where the program exits
/// right after `close` and takes every connection with it. Here the program
/// stays alive for seconds afterwards, so a connection that outlives the
/// deadline can only be closed by the deadline itself.
#[test]
fn the_shutdown_deadline_ends_the_requests_that_outlast_it() {
    let root = project_root("http-server-deadline-cut");
    let port = test_port();
    build_project(
        &root,
        format!(
            r#"
import {{ createRouter, HttpError, HttpReply, HttpRouter, HttpServer, HttpStatus, ServerOptions }} from "tyrus:http";
import {{ sleepAsync }} from "tyrus:task";

interface Slow {{
    readonly done: boolean;
}}

const startServer = (): HttpServer => {{
    const app: HttpRouter = createRouter();
    app.get("/slow", {{
        response: {{ 200: Slow }},
        handler: async (request, reply): Promise<void> => {{
            await sleepAsync(20000);
            reply.status(HttpStatus.Ok).send({{ done: true }});
        }},
    }});
    app.get("/ready", {{
        response: {{ 200: Slow }},
        handler: (request, reply): void => {{
            reply.status(HttpStatus.Ok).send({{ done: true }});
        }},
    }});
    try {{
        return app.start({port}, {{ host: "127.0.0.1", shutdownTimeout: "1s" }});
    }} catch (error: HttpError) {{
        console.error(`${{error.code}}: ${{error.message}}`);
        process.exit(1);
    }}
}};

const main = async (): Promise<void> => {{
    const server: HttpServer = startServer();
    await sleepAsync(1200);
    await server.close();
    // The process outlives the close by a wide margin, so nothing but the
    // deadline can be what closed the connection.
    await sleepAsync(12000);
    process.exit(0);
}};
"#
        ),
    );

    let mut server = Command::new(root.join("target").join("http-server-deadline-cut"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();

    let ready = wait_until_serving(port, &get("/ready"));
    assert_eq!(ready.status, 200);

    // The handler takes twenty seconds and the deadline is one, so the cut
    // lands around 2.2s in. The process is still running for ten seconds after
    // that, and the handler for eighteen.
    let started = Instant::now();
    let slow = send_once(port, &get("/slow"), Duration::from_secs(30));
    let elapsed = started.elapsed();
    let _ = server.kill();
    let _ = server.wait();
    let _ = fs::remove_dir_all(&root);

    assert!(
        slow.is_none(),
        "the request outlasted the deadline and was answered in full"
    );
    assert!(
        elapsed < Duration::from_secs(8),
        "the connection was left open for {elapsed:?}, so the deadline did not end it"
    );
}

/// Options that do not write `host` bind every interface, as no options at all
/// would.
///
/// The field exists in the struct whether or not the program wrote it, so
/// "absent" arrives as an empty string. Reading that as an address made
/// `app.start(port, { requestTimeout: "30s" })` refuse to start, complaining
/// about an address the program had never written.
#[test]
fn options_without_a_host_bind_every_interface() {
    let root = project_root("http-server-no-host");
    let port = test_port();
    build_project(
        &root,
        format!(
            r#"
import {{ createRouter, HttpError, HttpReply, HttpRouter, HttpServer, HttpStatus, ServerOptions }} from "tyrus:http";
import {{ sleepAsync }} from "tyrus:task";

interface Ready {{
    readonly done: boolean;
}}

const startServer = (): HttpServer => {{
    const app: HttpRouter = createRouter();
    app.get("/ready", {{
        response: {{ 200: Ready }},
        handler: (request, reply): void => {{
            reply.status(HttpStatus.Ok).send({{ done: true }});
        }},
    }});
    try {{
        return app.start({port}, {{ requestTimeout: "30s" }});
    }} catch (error: HttpError) {{
        console.error(`${{error.code}}: ${{error.message}}`);
        process.exit(1);
    }}
}};

const main = async (): Promise<void> => {{
    const server: HttpServer = startServer();
    await sleepAsync(20000);
    await server.close();
}};
"#
        ),
    );

    let mut server = Command::new(root.join("target").join("http-server-no-host"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();

    let ready = wait_until_serving(port, &get("/ready"));
    let _ = server.kill();
    let _ = server.wait();
    let _ = fs::remove_dir_all(&root);

    assert_eq!(ready.status, 200);
}
