use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 7140;

static RUNNING_SERVER: OnceLock<Arc<AtomicBool>> = OnceLock::new();
static SERVER_ROOT: OnceLock<Mutex<PathBuf>> = OnceLock::new();

pub fn ensure_dev_server(root: &Path, port: u16) {
    if let Some(mutex) = SERVER_ROOT.get() {
        if let Ok(mut guard) = mutex.lock() {
            *guard = root.to_path_buf();
        }
    } else {
        let _ = SERVER_ROOT.set(Mutex::new(root.to_path_buf()));
    }

    if RUNNING_SERVER.get().is_some() {
        return;
    }

    let running = Arc::new(AtomicBool::new(true));
    let _ = RUNNING_SERVER.set(Arc::clone(&running));

    let root_path = root.to_path_buf();
    thread::Builder::new()
        .name("tyrus-dev-server".to_string())
        .spawn(move || {
            run_server(&root_path, port, running);
        })
        .expect("could not spawn tyrus dev server thread");
}

pub fn serve_blocking(root: &Path, port: u16) {
    let running = Arc::new(AtomicBool::new(true));
    run_server(root, port, running);
}

fn run_server(initial_root: &Path, port: u16, running: Arc<AtomicBool>) {
    let address = format!("127.0.0.1:{port}");
    let listener = match TcpListener::bind(&address) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[Server]   could not bind to {address}: {e}");
            return;
        }
    };

    let _ = listener.set_nonblocking(true);

    while running.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                let current_root = SERVER_ROOT
                    .get()
                    .and_then(|m| m.lock().ok())
                    .map(|guard| guard.clone())
                    .unwrap_or_else(|| initial_root.to_path_buf());

                thread::spawn(move || {
                    handle_connection(stream, &current_root);
                });
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(15));
            }
            Err(_) => {
                thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

fn handle_connection(mut stream: TcpStream, root: &Path) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let mut buffer = [0u8; 4096];
    let bytes_read = match stream.read(&mut buffer) {
        Ok(n) if n > 0 => n,
        _ => return,
    };

    let request = String::from_utf8_lossy(&buffer[..bytes_read]);
    let mut lines = request.lines();
    let request_line = match lines.next() {
        Some(line) => line,
        None => return,
    };

    let parts: Vec<&str> = request_line.split_whitespace().collect();
    let method = if !parts.is_empty() { parts[0] } else { "" };
    if parts.len() < 2 || (method != "GET" && method != "HEAD" && method != "POST") {
        send_response(
            &mut stream,
            405,
            "Method Not Allowed",
            "text/plain",
            b"Method Not Allowed",
            true,
        );
        return;
    }

    let is_head = method == "HEAD";

    let raw_path = parts[1];
    let path_without_query = raw_path.split('?').next().unwrap_or("/");
    let decoded_path = percent_decode(path_without_query);

    if decoded_path.contains("..") {
        send_response(
            &mut stream,
            403,
            "Forbidden",
            "text/plain",
            b"Forbidden",
            true,
        );
        return;
    }

    let sanitized = decoded_path.trim_start_matches('/');
    let target_file = if sanitized.is_empty() {
        root.join("index.html")
    } else {
        root.join(sanitized)
    };

    if method == "POST" {
        if target_file.is_file() {
            if let Ok(content) = fs::read(&target_file) {
                let mime = guess_mime_type(&target_file);
                send_response(&mut stream, 200, "OK", mime, &content, true);
                return;
            }
        }
        let public_fallback = root.join("public").join(sanitized);
        if public_fallback.is_file() {
            if let Ok(content) = fs::read(&public_fallback) {
                let mime = guess_mime_type(&public_fallback);
                send_response(&mut stream, 200, "OK", mime, &content, true);
                return;
            }
        }
        send_response(
            &mut stream,
            200,
            "OK",
            "application/json",
            b"{\"ok\":true,\"status\":\"success\"}",
            true,
        );
        return;
    }

    if target_file.is_file() {
        if let Ok(content) = fs::read(&target_file) {
            let mime = guess_mime_type(&target_file);
            send_response(&mut stream, 200, "OK", mime, &content, !is_head);
            return;
        }
    }

    let public_fallback = root.join("public").join(sanitized);
    if public_fallback.is_file() {
        if let Ok(content) = fs::read(&public_fallback) {
            let mime = guess_mime_type(&public_fallback);
            send_response(&mut stream, 200, "OK", mime, &content, !is_head);
            return;
        }
    }

    if sanitized == "app.js" {
        for candidate in [
            root.join("target/web/app.js"),
            root.join("target/debug/app.js"),
        ] {
            if candidate.is_file() {
                if let Ok(content) = fs::read(&candidate) {
                    send_response(
                        &mut stream,
                        200,
                        "OK",
                        "application/javascript; charset=utf-8",
                        &content,
                        !is_head,
                    );
                    return;
                }
            }
        }
    }

    if target_file.is_dir() {
        let index = target_file.join("index.html");
        if index.is_file() {
            if let Ok(content) = fs::read(&index) {
                send_response(
                    &mut stream,
                    200,
                    "OK",
                    "text/html; charset=utf-8",
                    &content,
                    !is_head,
                );
                return;
            }
        }
    }

    if !sanitized.contains('.') {
        let index = root.join("index.html");
        if let Ok(content) = fs::read(&index) {
            send_response(
                &mut stream,
                200,
                "OK",
                "text/html; charset=utf-8",
                &content,
                !is_head,
            );
            return;
        }
    }

    send_response(
        &mut stream,
        404,
        "Not Found",
        "text/plain; charset=utf-8",
        b"404 Not Found",
        !is_head,
    );
}

fn send_response(
    stream: &mut TcpStream,
    status_code: u16,
    status_text: &str,
    content_type: &str,
    body: &[u8],
    send_body: bool,
) {
    let header = format!(
        "HTTP/1.1 {status_code} {status_text}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Cache-Control: no-cache\r\n\
         \r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    if send_body {
        let _ = stream.write_all(body);
    }
    let _ = stream.flush();
}

fn guess_mime_type(path: &Path) -> &'static str {
    match path.extension().and_then(|s| s.to_str()).unwrap_or("") {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "wasm" => "application/wasm",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn percent_decode(input: &str) -> String {
    let mut bytes = Vec::with_capacity(input.len());
    let mut chars = input.bytes();
    while let Some(b) = chars.next() {
        if b == b'%' {
            let h1 = chars.next();
            let h2 = chars.next();
            if let (Some(c1), Some(c2)) = (h1, h2) {
                if let Ok(hex_str) = std::str::from_utf8(&[c1, c2]) {
                    if let Ok(decoded) = u8::from_str_radix(hex_str, 16) {
                        bytes.push(decoded);
                        continue;
                    }
                }
                bytes.push(b'%');
                bytes.push(c1);
                bytes.push(c2);
            } else {
                bytes.push(b'%');
            }
        } else {
            bytes.push(b);
        }
    }
    String::from_utf8_lossy(&bytes).to_string()
}
