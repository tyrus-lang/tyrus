//! `fetch`, against a server this repository also compiled.
//!
//! Both ends are Tyrus programs on purpose: a client tested against a mock
//! proves the mock, and the pair proves that what one writes the other reads.
//!
//! A status is not a failure here. `404` arrives as an ordinary response with
//! `ok` false, because the request reached a server and got an answer;
//! collapsing that into the rejection a DNS failure produces would leave a
//! program unable to tell "the server said no" from "there was no server".

use std::fs;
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
    "description": "http client test"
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

fn build(root: &std::path::Path, name: &str, source: &str) {
    fs::write(root.join("src").join("main.tyr"), source).unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_tyrus"))
        .arg("build")
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "building `{name}` failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
}

/// Waits until the server answers, so the client does not race its start.
fn wait_until_serving(port: u16) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the server never came up on port {port}");
}

const SERVER: &str = r#"
import { BytesBody, createRouter, HttpError, HttpReply, HttpRouter, HttpStatus, ServerOptions, TextBody } from "tyrus:http";

interface Echo {
    got: string;
    size: i32;
}

const main = (): void => {
    const app: HttpRouter = createRouter();
    app.get("/hello", {
        response: { 200: TextBody },
        handler: (request, reply): void => {
            reply.status(HttpStatus.Ok).send("hello from tyrus");
        },
    });
    app.get("/blob", {
        response: { 200: BytesBody },
        handler: (request, reply): void => {
            // 0xFF is not valid UTF-8 and 0x00 ends a C string: bytes that
            // survive both survived the client too.
            const bytes: u8[] = [0, 255, 10];
            reply.status(HttpStatus.Ok).send(bytes);
        },
    });
    app.post("/echo", {
        body: TextBody,
        response: { 200: Echo },
        handler: (request, reply): void => {
            reply.status(HttpStatus.Ok).send({ got: request.body, size: request.body.length as i32 });
        },
    });
    try {
        app.listen(PORT, { host: "127.0.0.1" });
    } catch (error: HttpError) {
        console.error(`${error.code}: ${error.message}`);
    }
};
"#;

const CLIENT: &str = r#"
import { fetch, FetchOptions, HttpClientResponse, HttpError, HttpHeader } from "tyrus:http";

async function main(): Promise<void> {
    try {
        const hello: HttpClientResponse = await fetch("http://127.0.0.1:PORT/hello");
        console.log(hello.status(), hello.ok());
        console.log(hello.text());
        // Asked in one case, sent in another: a header name is not case
        // sensitive, and the client must agree.
        const kind: string? = hello.header("Content-Type");
        if (kind) {
            console.log(kind);
        }
        const absent: string? = hello.header("x-not-sent");
        console.log(absent ? "present" : "absent");
        hello.close();

        const blob: HttpClientResponse = await fetch("http://127.0.0.1:PORT/blob");
        const raw: u8[] = blob.bytes();
        console.log(raw.length as i32, raw[0] as i32, raw[1] as i32);
        blob.close();

        const posted: HttpClientResponse = await fetch.post("http://127.0.0.1:PORT/echo", {
            headers: [{ name: "content-type", value: "text/plain" }],
            body: "sent by the client",
            timeout: "10s",
        });
        console.log(posted.status(), posted.text());
        posted.close();

        // A status the server chose, not a failure the transport had.
        const missing: HttpClientResponse = await fetch("http://127.0.0.1:PORT/nope");
        console.log(missing.status(), missing.ok());
        missing.close();
    } catch (error: HttpError) {
        console.log("unexpected", error.code, error.message);
    }
}
"#;

#[test]
fn fetch_reads_what_a_tyrus_server_wrote() {
    let port = test_port();
    let server_root = project_root("http-client-server");
    build(
        &server_root,
        "server",
        &SERVER.replace("PORT", &port.to_string()),
    );
    let client_root = project_root("http-client");
    build(
        &client_root,
        "client",
        &CLIENT.replace("PORT", &port.to_string()),
    );

    let server = ServerProcess(Some(
        Command::new(server_root.join("target").join("http-client-server"))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap(),
    ));
    wait_until_serving(port);

    let output = Command::new(client_root.join("target").join("http-client"))
        .output()
        .unwrap();
    drop(server);
    let _ = fs::remove_dir_all(&server_root);
    let _ = fs::remove_dir_all(&client_root);

    assert!(
        output.status.success(),
        "the client failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        concat!(
            "200 true\n",
            "hello from tyrus\n",
            "text/plain; charset=utf-8\n",
            "absent\n",
            "3 0 255\n",
            "200 {\"got\": \"sent by the client\",\"size\": 18}\n",
            "404 false\n",
        )
    );
}

/// A request that never reaches a server rejects, and says why.
///
/// The code is what the caller acts on: a connection refused is not a name that
/// does not resolve, and neither is a clock that ran out.
#[test]
fn a_request_that_reaches_nobody_rejects_with_a_code() {
    let root = project_root("http-client-unreachable");
    // Port 1 on the loopback: nothing listens there, and nothing may without
    // privileges, so the connection is refused rather than answered.
    build(
        &root,
        "client",
        r#"
import { fetch, HttpClientResponse, HttpError } from "tyrus:http";

async function main(): Promise<void> {
    try {
        const response: HttpClientResponse = await fetch("http://127.0.0.1:1/nothing");
        console.log("answered", response.status());
        response.close();
    } catch (error: HttpError) {
        console.log(error.code);
    }
}
"#,
    );
    let output = Command::new(root.join("target").join("http-client-unreachable"))
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&root);

    assert!(
        output.status.success(),
        "the client failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "ERR_HTTP_FETCH_CONNECT\n"
    );
}

/// A redirect to another origin does not carry the credentials.
///
/// This is the property nobody notices breaking: the request still succeeds,
/// the body still arrives, and the only difference is that a bearer token was
/// handed to a host the caller never addressed. It is pinned here because it is
/// inherited from the transport rather than written in this repository, and an
/// inherited guarantee is one a dependency bump can quietly remove.
///
/// The same-origin half is what keeps the rule from being over-broad: stripping
/// on every redirect would break the ordinary case of a server sending a client
/// from one of its own paths to another.
#[test]
fn a_redirect_to_another_origin_drops_the_credentials() {
    let first = test_port();
    let second = test_port();
    let mut origins = Command::new("python3")
        .arg("-c")
        .arg(
            ORIGINS
                .replace("FIRST_PORT", &first.to_string())
                .replace("SECOND_PORT", &second.to_string()),
        )
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // The script prints one line once both listeners are bound.
    {
        use std::io::{BufRead, BufReader};
        let stdout = origins.stdout.take().unwrap();
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert_eq!(line.trim(), "ready", "the origins did not start");
    }

    let root = project_root("http-client-redirect");
    build(
        &root,
        "client",
        &r#"
import { fetch, FetchOptions, HttpClientResponse, HttpError, HttpHeader } from "tyrus:http";

async function probe(url: string): Promise<void> throws HttpError {
    const answer: HttpClientResponse = await fetch(url, {
        headers: [
            { name: "authorization", value: "Bearer secret" },
            { name: "cookie", value: "session=secret" },
        ],
    });
    console.log(answer.text());
    answer.close();
}

async function main(): Promise<void> {
    try {
        await probe("http://127.0.0.1:PORT_A/same");
        await probe("http://127.0.0.1:PORT_A/cross");
        // `redirects: 0` follows none, so the redirect itself is the answer.
        const direct: HttpClientResponse = await fetch("http://127.0.0.1:PORT_A/cross", { redirects: 0 });
        console.log(direct.status());
        direct.close();
    } catch (error: HttpError) {
        console.log("unexpected", error.code);
    }
}
"#
        .replace("PORT_A", &first.to_string()),
    );
    let output = Command::new(root.join("target").join("http-client-redirect"))
        .output()
        .unwrap();
    let _ = origins.kill();
    let _ = origins.wait();
    let _ = fs::remove_dir_all(&root);

    assert!(
        output.status.success(),
        "the client failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        concat!(
            "authorization=Bearer secret|cookie=session=secret\n",
            "authorization=<absent>|cookie=<absent>\n",
            "302\n",
        )
    );
}

/// Two origins on the loopback: one redirects, both echo what they received.
///
/// A different port is a different origin, which is all this needs to be.
const ORIGINS: &str = r#"
import http.server, threading, time

PORT_A, PORT_B = FIRST_PORT, SECOND_PORT

def echo(handler):
    auth = handler.headers.get("Authorization", "<absent>")
    cookie = handler.headers.get("Cookie", "<absent>")
    body = f"authorization={auth}|cookie={cookie}".encode()
    handler.send_response(200)
    handler.send_header("Content-Type", "text/plain")
    handler.send_header("Content-Length", str(len(body)))
    handler.end_headers()
    handler.wfile.write(body)

class A(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/cross":
            self.send_response(302)
            self.send_header("Location", f"http://127.0.0.1:{PORT_B}/landing")
            self.end_headers()
        elif self.path == "/same":
            self.send_response(302)
            self.send_header("Location", f"http://127.0.0.1:{PORT_A}/landing")
            self.end_headers()
        else:
            echo(self)
    def log_message(self, *a): pass

class B(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        echo(self)
    def log_message(self, *a): pass

for port, handler in ((PORT_A, A), (PORT_B, B)):
    srv = http.server.HTTPServer(("127.0.0.1", port), handler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
print("ready", flush=True)
time.sleep(120)
"#;

/// The verbs hang off `fetch` itself.
///
/// Not exported on their own: `import { get, post }` would put those two names
/// in the scope of every file that wanted one, and `get` is a name a program
/// has its own uses for. Written on `fetch`, they cost no name at all.
///
/// The verb decides the method, so writing `method` in the options of one is
/// refused rather than resolved by a precedence rule: two places saying what a
/// request is would eventually disagree, and the reader would have to know
/// which one wins.
#[test]
fn the_verbs_send_what_they_name() {
    let port = test_port();
    let server_root = project_root("http-verbs-server");
    build(
        &server_root,
        "server",
        &SERVER.replace("PORT", &port.to_string()),
    );
    let client_root = project_root("http-verbs");
    build(
        &client_root,
        "client",
        &r#"
import { fetch, FetchOptions, HttpClientResponse, HttpError, HttpHeader } from "tyrus:http";

async function main(): Promise<void> {
    try {
        const got: HttpClientResponse = await fetch.get("http://127.0.0.1:PORT/hello");
        console.log(got.status(), got.text());
        got.close();

        const posted: HttpClientResponse = await fetch.post("http://127.0.0.1:PORT/echo", {
            headers: [{ name: "content-type", value: "text/plain" }],
            body: "by the verb",
        });
        console.log(posted.status(), posted.text());
        posted.close();

        // A verb with no options at all still sends its method, which `HEAD`
        // proves by answering with the headers and no body.
        const head: HttpClientResponse = await fetch.head("http://127.0.0.1:PORT/hello");
        console.log(head.status(), head.text().length as i32);
        head.close();
    } catch (error: HttpError) {
        console.log("unexpected", error.code);
    }
}
"#
        .replace("PORT", &port.to_string()),
    );

    let server = ServerProcess(Some(
        Command::new(server_root.join("target").join("http-verbs-server"))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap(),
    ));
    wait_until_serving(port);
    let output = Command::new(client_root.join("target").join("http-verbs"))
        .output()
        .unwrap();
    drop(server);
    let _ = fs::remove_dir_all(&server_root);
    let _ = fs::remove_dir_all(&client_root);

    assert!(
        output.status.success(),
        "the client failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        concat!(
            "200 hello from tyrus\n",
            "200 {\"got\": \"by the verb\",\"size\": 11}\n",
            "200 0\n",
        )
    );
}

/// `method` is not an option at all: the verb is what names it.
///
/// Refused in both forms, because a reader arriving from the web `fetch` will
/// write it in either. The generic "expected `FetchOptions`, found `object`"
/// that a removed field otherwise produces is suppressed, since it says nothing
/// the reader can act on once the specific message named the fix.
#[test]
fn a_method_option_is_refused_and_says_what_to_write() {
    let root = project_root("http-verbs-method");
    fs::write(
        root.join("src").join("main.tyr"),
        r#"
import { fetch, FetchOptions, HttpClientResponse, HttpError } from "tyrus:http";

async function main(): Promise<void> {
    try {
        const verb: HttpClientResponse = await fetch.post("http://example.com", { method: "GET" });
        verb.close();
        const plain: HttpClientResponse = await fetch("http://example.com", { method: "POST" });
        plain.close();
    } catch (error: HttpError) {
        console.log(error.code);
    }
}
"#,
    )
    .unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_tyrus"))
        .arg("build")
        .current_dir(&root)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&build.stderr).into_owned();
    let _ = fs::remove_dir_all(&root);

    assert!(!build.status.success(), "both calls should be refused");
    assert_eq!(
        stderr.matches("E3295").count(),
        2,
        "both forms should be refused, once each:\n{stderr}"
    );
    assert!(
        stderr.contains("`method` is not a `fetch` option"),
        "unexpected diagnostic:\n{stderr}"
    );
    assert!(
        stderr.contains("write `fetch.post(url, ...)`"),
        "the refusal does not say what to write instead:\n{stderr}"
    );
    // The generic mismatch would repeat the complaint without naming the fix.
    assert!(
        !stderr.contains("found `object`"),
        "the generic mismatch was not suppressed:\n{stderr}"
    );
}

/// A program may name its own value `fetch`, and then the methods are its own.
///
/// The recognizer keys on the import rather than on the spelling, which is what
/// keeps a language feature from claiming a name a program already used.
#[test]
fn a_local_named_fetch_keeps_its_own_methods() {
    let root = project_root("http-verbs-shadow");
    fs::write(
        root.join("src").join("main.tyr"),
        r#"
interface Mine {
    readonly name: string;
}

const nameOf = (value: &Mine): string => {
    return value.name.copy();
};

function main(): void {
    const fetch: Mine = { name: "local" };
    console.log(nameOf(&fetch));
}
"#,
    )
    .unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_tyrus"))
        .arg("build")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "a local named `fetch` was refused:\n{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let output = Command::new(root.join("target").join("http-verbs-shadow"))
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&root);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "local\n");
}
