//! HTTPS with a certificate and key the program names.
//!
//! The point of these tests is that the encryption is real from the outside: a
//! TLS client completes a handshake against the certificate the program pointed
//! at, and a plaintext request to the same port gets nothing. A unit test on
//! the loading code could not tell those apart.

use rustls::pki_types::pem::PemObject;
use std::fs;
use std::io::{Read, Write};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("tls")
        .join(name)
}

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
    "description": "http tls test"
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

/// Builds and starts a server whose `listen` options are written by the caller.
fn build_server(name: &str, port: u16, options: &str) -> (std::path::PathBuf, ServerProcess) {
    let root = project_root(name);
    fs::write(
        root.join("src").join("main.tyr"),
        format!(
            r#"
import {{ createRouter, HttpError, HttpReply, HttpRouter, HttpStatus, ServerOptions, TlsOptions }} from "tyrus:http";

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
        app.listen({port}, {{ host: "127.0.0.1"{options} }});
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
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    (root, ServerProcess::new(server))
}

/// A server process that is killed however the test ends.
///
/// A test that panics between spawning and killing leaves the server running
/// and holding its port. Nothing notices at the time: the failure lands on
/// whatever test runs next and finds an address in use, or worse, gets an
/// answer from a server it did not start.
struct ServerProcess(Option<std::process::Child>);

impl ServerProcess {
    fn new(child: std::process::Child) -> Self {
        Self(Some(child))
    }

    /// Waits for the process to end on its own and takes its output.
    fn into_output(mut self) -> std::process::Output {
        self.0
            .take()
            .expect("the child is taken exactly once")
            .wait_with_output()
            .unwrap()
    }
}

impl Drop for ServerProcess {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// A client that trusts exactly the test authority and nothing else.
///
/// Trusting only this one is what makes the test prove something: a client that
/// accepted any certificate would pass against a server presenting anything at
/// all, including one that was never configured.
fn tls_client_config() -> Arc<rustls::ClientConfig> {
    let mut roots = rustls::RootCertStore::empty();
    let certificate = rustls::pki_types::CertificateDer::from_pem_file(fixture("ca.cert.pem"))
        .expect("the fixture authority is readable PEM");
    roots
        .add(certificate)
        .expect("the fixture certificate is a usable root");
    Arc::new(
        rustls::ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth(),
    )
}

/// Sends one HTTPS request and returns the raw response, or the handshake error.
fn https_get(port: u16) -> Result<String, String> {
    let server_name = rustls::pki_types::ServerName::try_from("localhost").unwrap();
    let mut connection = rustls::ClientConnection::new(tls_client_config(), server_name)
        .map_err(|error| error.to_string())?;
    let mut socket =
        std::net::TcpStream::connect(("127.0.0.1", port)).map_err(|error| error.to_string())?;
    socket
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let mut stream = rustls::Stream::new(&mut connection, &mut socket);
    stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .map_err(|error| error.to_string())?;
    stream.flush().map_err(|error| error.to_string())?;
    let mut raw = Vec::new();
    // A server that closes the connection ends the read; `close_notify` missing
    // at the end is not a failure for a message that already arrived whole.
    let _ = stream.read_to_end(&mut raw);
    Ok(String::from_utf8_lossy(&raw).into_owned())
}

fn wait_until_serving_https(port: u16) {
    let deadline = Instant::now() + Duration::from_secs(30);
    // The last failure is kept and reported: "never answered" on its own says
    // nothing about whether the server was absent, refused the handshake, or
    // answered something unexpected, and those are three different bugs.
    let mut last = String::from("no attempt was made");
    while Instant::now() < deadline {
        match https_get(port) {
            Ok(response) if response.contains("200") => return,
            Ok(response) => last = format!("answered without a 200:\n{response}"),
            Err(error) => last = error,
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("the HTTPS server never answered on port {port}: {last}");
}

fn stop(root: std::path::PathBuf, server: ServerProcess) {
    drop(server);
    let _ = fs::remove_dir_all(&root);
}

fn tls_options() -> String {
    format!(
        ", tls: {{ cert: \"{}\", key: \"{}\" }}",
        fixture("localhost.cert.pem").display(),
        fixture("localhost.key.pem").display()
    )
}

/// The server answers over TLS, and the certificate it presents is the one the
/// program named.
#[test]
fn a_server_with_a_certificate_serves_https() {
    let port = test_port();
    let (root, server) = build_server("http-tls-serves", port, &tls_options());
    wait_until_serving_https(port);

    let response = https_get(port).expect("the handshake succeeds against the fixture root");
    stop(root, server);

    assert!(
        response.contains("200"),
        "expected a 200 over TLS, got:\n{response}"
    );
    assert!(
        response.contains("\"ok\": true"),
        "expected the handler's body over TLS, got:\n{response}"
    );
}

/// A plaintext request to a TLS port is not served.
///
/// Without this the test above would still pass on a server that had quietly
/// ignored the `tls` option and was answering in the clear.
#[test]
fn a_plaintext_request_to_a_tls_port_is_not_served() {
    let port = test_port();
    let (root, server) = build_server("http-tls-plaintext", port, &tls_options());
    wait_until_serving_https(port);

    let mut socket = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    socket
        .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut raw = String::new();
    let _ = socket.read_to_string(&mut raw);
    stop(root, server);

    assert!(
        !raw.contains("200 OK"),
        "a plaintext request was served on a TLS port:\n{raw}"
    );
}

/// A certificate path that names no file stops the server at `listen`.
///
/// Reported to whoever started the server rather than to whoever connects: the
/// mistake is in how the server was started, and a server that started anyway
/// would be one serving plaintext on a port meant to be encrypted.
#[test]
fn a_missing_certificate_is_reported_by_listen() {
    let port = test_port();
    let options = format!(
        ", tls: {{ cert: \"{}\", key: \"{}\" }}",
        fixture("does-not-exist.cert.pem").display(),
        fixture("localhost.key.pem").display()
    );
    let (root, server) = build_server("http-tls-missing-cert", port, &options);
    let stderr = String::from_utf8_lossy(&server.into_output().stderr).into_owned();
    let _ = fs::remove_dir_all(&root);

    assert!(
        stderr.contains("ERR_HTTP_TLS"),
        "expected a structured TLS error, got:\n{stderr}"
    );
    assert!(
        stderr.contains("certificate file does not exist"),
        "the error should name which file and why, got:\n{stderr}"
    );
}

/// A key that does not belong to the certificate is refused.
///
/// The pair is checked when the server starts rather than at the first
/// handshake, so the failure names the configuration instead of appearing as
/// every client being unable to connect.
#[test]
fn a_key_that_does_not_match_the_certificate_is_refused() {
    let port = test_port();
    // A second key, kept in its own directory so it outlives the project the
    // server is built in, and generated here so the mismatch is real rather
    // than a file that merely fails to parse.
    let keys = project_root("http-tls-other-key");
    let other_key = keys.join("other.key.pem");
    let generated = Command::new("openssl")
        .args([
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-keyout",
            other_key.to_str().unwrap(),
            "-out",
            keys.join("other.cert.pem").to_str().unwrap(),
            "-days",
            "1",
            "-nodes",
            "-subj",
            "/CN=other",
        ])
        .output();
    if !generated
        .map(|output| output.status.success())
        .unwrap_or(false)
    {
        // `openssl` is not part of the toolchain this project requires, so its
        // absence skips the case rather than failing it. The tests above do not
        // depend on it.
        let _ = fs::remove_dir_all(&keys);
        return;
    }

    let options = format!(
        ", tls: {{ cert: \"{}\", key: \"{}\" }}",
        fixture("localhost.cert.pem").display(),
        other_key.display()
    );
    let (root, server) = build_server("http-tls-mismatch", port, &options);
    let stderr = String::from_utf8_lossy(&server.into_output().stderr).into_owned();
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&keys);

    assert!(
        stderr.contains("ERR_HTTP_TLS"),
        "expected a structured TLS error, got:\n{stderr}"
    );
    assert!(
        stderr.contains("does not match"),
        "the error should say the pair does not match, got:\n{stderr}"
    );
}
