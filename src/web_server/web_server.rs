use std::fs;
use std::hash::{Hash, Hasher};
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
static DEV_ASSET_REVISIONS: OnceLock<Mutex<Option<DevAssetRevisions>>> = OnceLock::new();
static DEV_INSPECTOR_ENABLED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, PartialEq, Eq)]
struct DevAssetRevisions {
    js: String,
    css: Option<String>,
}

pub fn ensure_dev_server_with_inspector(
    root: &Path,
    port: u16,
    dev_inspector: bool,
    open_browser: bool,
) {
    DEV_INSPECTOR_ENABLED.store(dev_inspector, Ordering::Relaxed);
    if let Some(mutex) = SERVER_ROOT.get() {
        if let Ok(mut guard) = mutex.lock() {
            *guard = root.to_path_buf();
        }
    } else {
        let _ = SERVER_ROOT.set(Mutex::new(root.to_path_buf()));
    }
    let revisions = dev_asset_revisions(root);
    let revision_slot = DEV_ASSET_REVISIONS.get_or_init(|| Mutex::new(None));
    if let Ok(mut current) = revision_slot.lock() {
        *current = revisions;
    }

    if RUNNING_SERVER.get().is_some() {
        return;
    }

    let requested_port = port;
    let (listener, port) = match bind_available_port(requested_port) {
        Ok(bound) => bound,
        Err(error) => {
            eprintln!("[Server]   {error}");
            return;
        }
    };
    if port != requested_port {
        eprintln!("[Server]   port {requested_port} is occupied; using {port} instead");
    }

    let running = Arc::new(AtomicBool::new(true));
    let _ = RUNNING_SERVER.set(Arc::clone(&running));
    eprintln!("[Serving]  http://localhost:{port}");

    let root_path = root.to_path_buf();
    thread::Builder::new()
        .name("tyrus-dev-server".to_string())
        .spawn(move || {
            run_server(&root_path, listener, running);
        })
        .expect("could not spawn tyrus dev server thread");
    if open_browser {
        let url = format!("http://localhost:{port}");
        if let Err(error) = open::that(&url) {
            eprintln!("[Browser]  could not open {url}: {error}");
            eprintln!("[Browser]  open the URL manually in your browser");
        }
    }
}

pub fn serve_blocking(root: &Path, port: u16) {
    DEV_INSPECTOR_ENABLED.store(false, Ordering::Relaxed);
    let running = Arc::new(AtomicBool::new(true));
    match bind_available_port(port) {
        Ok((listener, bound_port)) => {
            if bound_port != port {
                eprintln!("[Server]   port {port} is occupied; using {bound_port} instead");
            }
            eprintln!("[Serving]  http://localhost:{bound_port} (Press Ctrl+C to stop...)");
            run_server(root, listener, running);
        }
        Err(error) => eprintln!("[Server]   {error}"),
    }
}

fn bind_available_port(start_port: u16) -> Result<(TcpListener, u16), String> {
    select_available_port(start_port, |port| TcpListener::bind(("127.0.0.1", port)))
}

fn select_available_port<T>(
    start_port: u16,
    mut bind: impl FnMut(u16) -> std::io::Result<T>,
) -> Result<(T, u16), String> {
    for port in start_port..=u16::MAX {
        match bind(port) {
            Ok(listener) => return Ok((listener, port)),
            Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => continue,
            Err(error) => {
                return Err(format!("could not bind to 127.0.0.1:{port}: {error}"));
            }
        }
    }
    Err(format!(
        "no available port from {start_port} through {}",
        u16::MAX
    ))
}

fn run_server(initial_root: &Path, listener: TcpListener, running: Arc<AtomicBool>) {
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
    if sanitized == "__tyrus/dev/revision" {
        if DEV_INSPECTOR_ENABLED.load(Ordering::Relaxed) {
            let revisions = DEV_ASSET_REVISIONS
                .get()
                .and_then(|slot| slot.lock().ok())
                .and_then(|current| current.clone());
            let revision = match revisions {
                Some(revisions) => {
                    serde_json::json!({ "js": revisions.js, "css": revisions.css }).to_string()
                }
                None => r#"{"js":null,"css":null}"#.to_string(),
            };
            send_response(
                &mut stream,
                200,
                "OK",
                "application/json; charset=utf-8",
                revision.as_bytes(),
                !is_head,
            );
        } else {
            send_response(
                &mut stream,
                404,
                "Not Found",
                "text/plain; charset=utf-8",
                b"Not Found",
                !is_head,
            );
        }
        return;
    }
    if let Some((status_code, status_text, content_type, body)) =
        dev_inspector_response(sanitized, DEV_INSPECTOR_ENABLED.load(Ordering::Relaxed))
    {
        send_response(
            &mut stream,
            status_code,
            status_text,
            content_type,
            body,
            !is_head,
        );
        return;
    }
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
            send_file_response(&mut stream, mime, content, !is_head);
            return;
        }
    }

    let public_fallback = root.join("public").join(sanitized);
    if public_fallback.is_file() {
        if let Ok(content) = fs::read(&public_fallback) {
            let mime = guess_mime_type(&public_fallback);
            send_file_response(&mut stream, mime, content, !is_head);
            return;
        }
    }

    if let Some(candidate) = resolve_dev_artifact(root, sanitized) {
        if let Ok(content) = fs::read(&candidate) {
            let mime = guess_mime_type(&candidate);
            send_file_response(&mut stream, mime, content, !is_head);
            return;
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
            send_file_response(&mut stream, "text/html; charset=utf-8", content, !is_head);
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

fn resolve_dev_artifact(root: &Path, relative_path: &str) -> Option<PathBuf> {
    [root.join("target/web"), root.join("target/debug")]
        .into_iter()
        .map(|directory| directory.join(relative_path))
        .find(|candidate| candidate.is_file())
}

fn dev_asset_revision(root: &Path, filename: &str) -> Option<String> {
    let path = resolve_dev_artifact(root, filename)?;
    let content = fs::read(path).ok()?;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    content.hash(&mut hasher);
    Some(format!("{:016x}", hasher.finish()))
}

fn dev_asset_revisions(root: &Path) -> Option<DevAssetRevisions> {
    Some(DevAssetRevisions {
        js: dev_asset_revision(root, "app.js")?,
        css: dev_asset_revision(root, "app.css"),
    })
}

fn send_file_response(stream: &mut TcpStream, mime: &str, mut content: Vec<u8>, send_body: bool) {
    if DEV_INSPECTOR_ENABLED.load(Ordering::Relaxed) && mime.starts_with("text/html") {
        content = inject_inspector_script(content);
    }
    send_response(stream, 200, "OK", mime, &content, send_body);
}

fn inject_inspector_script(content: Vec<u8>) -> Vec<u8> {
    let Ok(html) = String::from_utf8(content.clone()) else {
        return content;
    };
    let script = "<script src=\"/__tyrus/dev-reload.js\"></script><script src=\"/__tyrus/devtools.js\"></script>";
    let injected = if let Some(index) = html.to_ascii_lowercase().rfind("</body>") {
        format!("{}{}{}", &html[..index], script, &html[index..])
    } else {
        format!("{html}{script}")
    };
    injected.into_bytes()
}

fn dev_inspector_response(
    path: &str,
    enabled: bool,
) -> Option<(u16, &'static str, &'static str, &'static [u8])> {
    let (content_type, body) = match path {
        "__tyrus/inspector" => ("text/html; charset=utf-8", DEV_INSPECTOR_HTML.as_bytes()),
        "__tyrus/devtools.js" => (
            "application/javascript; charset=utf-8",
            DEV_INSPECTOR_SCRIPT.as_bytes(),
        ),
        "__tyrus/dev-reload.js" => (
            "application/javascript; charset=utf-8",
            DEV_RELOAD_SCRIPT.as_bytes(),
        ),
        _ => return None,
    };
    if enabled {
        Some((200, "OK", content_type, body))
    } else {
        Some((404, "Not Found", "text/plain", b"Not Found"))
    }
}

const DEV_INSPECTOR_SCRIPT: &str = r#"(() => {
  if (window.__tyrusInspectorInstalled) return;
  window.__tyrusInspectorInstalled = true;
  const runtimeWindow = window.opener && !window.opener.closed && window.opener.__TYRUS_WEB_DEVTOOLS__ ? window.opener : window;
  const standalone = window.location.pathname.endsWith("/__tyrus/inspector");
  const host = document.createElement("div");
  host.id = "__tyrus_devtools_host";
  host.style.cssText = "position:fixed;z-index:2147483647;right:16px;bottom:16px;font:12px/1.45 ui-monospace,SFMono-Regular,Consolas,monospace;color:#e5e7eb";
  const shadow = host.attachShadow({ mode: "closed" });
  const style = document.createElement("style");
  style.textContent = `:host{all:initial}button,input,select{font:inherit}button{cursor:pointer;color:inherit;background:#263244;border:1px solid #475569;border-radius:6px;padding:6px 9px}button:hover{background:#334155}.panel{display:none;width:min(680px,calc(100vw - 32px));height:min(520px,calc(100vh - 80px));margin-bottom:8px;background:#101827;border:1px solid #334155;border-radius:10px;box-shadow:0 12px 40px #0009;overflow:hidden}.panel.open{display:flex;flex-direction:column}.head{display:flex;align-items:center;justify-content:space-between;padding:10px 12px;border-bottom:1px solid #334155}.title{font-weight:700;color:#65d9ad}.filters,.tabs{display:flex;gap:6px;padding:8px 10px;border-bottom:1px solid #273449}.filters input{flex:1;min-width:80px;background:#0b1220;border:1px solid #475569;border-radius:5px;padding:6px;color:inherit}.tabs button.active{border-color:#65d9ad;color:#65d9ad}.content{overflow:auto;padding:10px;flex:1}.row{padding:8px 9px;margin-bottom:6px;background:#182234;border-radius:6px;overflow-wrap:anywhere}.muted{color:#94a3b8}.badge{color:#65d9ad}.empty{padding:16px;color:#94a3b8} .foot{padding:7px 10px;color:#94a3b8;border-top:1px solid #273449}`;
  const panel = document.createElement("section"); panel.className = "panel";
  const head = document.createElement("header"); head.className = "head";
  const title = document.createElement("span"); title.className = "title"; title.textContent = "Tyrus Reactive Inspector";
  const detached = document.createElement("button"); detached.textContent = "Open separate window";
  detached.addEventListener("click", () => window.open("/__tyrus/inspector", "tyrus-reactive-inspector", "popup,width=980,height=760,resizable=yes,scrollbars=yes"));
  const close = document.createElement("button"); close.textContent = "Close";
  head.append(title, detached, close);
  const filters = document.createElement("div"); filters.className = "filters";
  const search = document.createElement("input"); search.type = "search"; search.placeholder = "Search ids, names, routes, or dependencies";
  const kind = document.createElement("select"); kind.setAttribute("aria-label", "Filter by reactive node type");
  const componentFilter = document.createElement("select"); componentFilter.setAttribute("aria-label", "Filter by component");
  const routeFilter = document.createElement("select"); routeFilter.setAttribute("aria-label", "Filter by route");
  for (const value of ["all", "signal", "computed", "effect", "owner", "resource", "event"]) { const option = document.createElement("option"); option.value = value; option.textContent = value; kind.append(option); }
  filters.append(search, kind, componentFilter, routeFilter);
  const tabs = document.createElement("nav"); tabs.className = "tabs";
  const content = document.createElement("main"); content.className = "content";
  const foot = document.createElement("footer"); foot.className = "foot"; foot.textContent = "Values are redacted by default. Shortcut: Alt+Shift+Y. No data leaves this browser.";
  const views = ["signals", "effects", "resources", "owners", "timeline"]; let active = "signals";
  const buttons = new Map();
  for (const view of views) { const button = document.createElement("button"); button.textContent = view; button.addEventListener("click", () => { active = view; render(); }); buttons.set(view, button); tabs.append(button); }
  panel.append(head, filters, tabs, content, foot);
  const setOpen = value => { if (value && !host.isConnected) document.documentElement.append(host); panel.classList.toggle("open", value); if (!value && !standalone) host.remove(); if (value) render(); };
  close.addEventListener("click", () => standalone ? window.close() : setOpen(false));
  shadow.append(style, panel);
  if (standalone) document.documentElement.append(host);
  const render = () => {
    for (const [view, button] of buttons) button.classList.toggle("active", view === active);
    content.replaceChildren();
    const state = runtimeWindow.__TYRUS_WEB_DEVTOOLS__?.snapshot?.();
    if (!state) { const waiting = document.createElement("div"); waiting.className = "empty"; waiting.textContent = "Waiting for the application runtime…"; content.append(waiting); return; }
    const ownerById = new Map(state.owners.map(owner => [owner.id, owner]));
    const signalById = new Map(state.signals.map(signal => [signal.id, signal]));
    const effectById = new Map(state.effects.map(effect => [effect.id, effect]));
    const resourceById = new Map(state.resources.map(resource => [resource.id, resource]));
    const updateOptions = (select, title, values) => {
      const previous = select.value;
      select.replaceChildren();
      const all = document.createElement("option"); all.value = "all"; all.textContent = title; select.append(all);
      for (const value of values) { const option = document.createElement("option"); option.value = value; option.textContent = value; select.append(option); }
      if (values.includes(previous)) select.value = previous;
    };
    updateOptions(componentFilter, "All components", [...new Set(state.owners.map(owner => owner.label).filter(Boolean))].sort());
    updateOptions(routeFilter, "All routes", [...new Set([state.route, ...state.owners.map(owner => owner.route), ...state.signals.map(signal => signal.route), ...state.effects.map(effect => effect.route), ...state.resources.map(resource => resource.route)].filter(Boolean))].sort());
    const list = active === "signals" ? state.signals : active === "effects" ? state.effects : active === "resources" ? state.resources : active === "owners" ? state.owners : state.timeline;
    const itemKind = item => active === "effects" ? "effect" : active === "owners" ? "owner" : active === "resources" ? "resource" : item.kind;
    const rows = list.filter(item => {
      const related = item.signal ? signalById.get(item.signal) : item.effect ? effectById.get(item.effect) : item.resource ? resourceById.get(item.resource) : null;
      let owner = ownerById.get(item.owner ?? related?.owner);
      let componentName = item.label || "";
      let ownerRoute = "";
      while (owner) {
        if (!componentName && owner.label) componentName = owner.label;
        if (!ownerRoute && owner.route) ownerRoute = owner.route;
        owner = ownerById.get(owner.parent);
      }
      const componentMatches = componentFilter.value === "all" || componentName === componentFilter.value;
      const routeMatches = routeFilter.value === "all" || item.route === routeFilter.value || related?.route === routeFilter.value || ownerRoute === routeFilter.value;
      return componentMatches && routeMatches && (kind.value === "all" || active === "timeline" || itemKind(item) === kind.value) && JSON.stringify(item).toLowerCase().includes(search.value.toLowerCase());
    });
    foot.textContent = `Route: ${state.route || "unknown"}. Values are redacted by default. Shortcut: Alt+Shift+Y. No data leaves this browser.`;
    if (active === "timeline" && state.warnings.length) { const warning = document.createElement("div"); warning.className = "row"; warning.textContent = state.warnings.join(" "); content.append(warning); }
    if (!rows.length && !(active === "timeline" && state.warnings.length)) { const empty = document.createElement("div"); empty.className = "empty"; empty.textContent = `No ${active} match the current filters.`; content.append(empty); return; }
    for (const item of rows.slice(-300).reverse()) { const row = document.createElement("article"); row.className = "row"; const location = item.location ? ` · ${item.location.file}:${item.location.line}:${item.location.column}` : ""; const label = active === "signals" ? `${item.kind} #${item.id} = ${JSON.stringify(item.value)} · owner ${item.owner ?? "root"}${location}` : active === "effects" ? `effect #${item.id} · ${item.active ? "active" : "disposed"} · ${item.runs} runs · ${item.durationMs} ms · reads signals ${item.dependencies.join(", ") || "none"} · owner ${item.owner ?? "root"}${location}` : active === "resources" ? `resource #${item.id} · ${item.status} · ${JSON.stringify(item.value)} · owner ${item.owner ?? "root"}` : active === "owners" ? `scope #${item.id} · ${item.label || "anonymous"} · parent ${item.parent ?? "root"} · active` : `${new Date(item.time).toLocaleTimeString()} · ${item.type} · ${JSON.stringify(item)}`; row.textContent = label; content.append(row); }
  };
  search.addEventListener("input", render); kind.addEventListener("change", render); componentFilter.addEventListener("change", render); routeFilter.addEventListener("change", render);
  window.addEventListener("keydown", event => { if (event.altKey && event.shiftKey && event.key.toLowerCase() === "y") { event.preventDefault(); if (standalone) { window.focus(); render(); } else setOpen(!panel.classList.contains("open")); } });
  window.setInterval(() => { if (panel.classList.contains("open")) render(); }, 750);
  if (standalone) {
    host.style.cssText = "position:fixed;inset:0;z-index:2147483647;font:12px/1.45 ui-monospace,SFMono-Regular,Consolas,monospace;color:#e5e7eb;background:#0b1220";
    panel.classList.add("open"); panel.style.width = "100%"; panel.style.height = "100%"; panel.style.margin = "0"; panel.style.borderRadius = "0"; panel.style.boxSizing = "border-box";
    detached.hidden = true;
    close.textContent = "Close window";
    render();
  }
})();"#;

const DEV_RELOAD_SCRIPT: &str = r#"(() => {
  if (window.__tyrusDevReloadInstalled) return;
  window.__tyrusDevReloadInstalled = true;
  const findStylesheet = () => [...document.querySelectorAll('link[rel~="stylesheet"]')].find(link => new URL(link.href).pathname.endsWith("/app.css"));
  let currentRevision = null;
  let polling = false;
  let reportedError = false;
  const readRevision = async () => {
    const response = await fetch("/__tyrus/dev/revision", { cache: "no-store" });
    if (!response.ok) return null;
    return response.json();
  };
  const poll = async () => {
    if (polling) return;
    polling = true;
    try {
      const revision = await readRevision();
      if (!revision?.js) return;
      if (currentRevision === null) { currentRevision = revision; return; }
      if (revision.js !== currentRevision.js) {
        window.location.reload();
        return;
      }
      if (revision.css === currentRevision.css) return;
      if (!revision.css) {
        window.location.reload();
        return;
      }
      const currentStylesheet = findStylesheet();
      if (!currentStylesheet) {
        currentRevision = revision;
        window.location.reload();
        return;
      }
      const nextUrl = new URL(currentStylesheet.href);
      nextUrl.searchParams.set("__tyrus_dev", revision.css);
      currentStylesheet.href = nextUrl.href;
      currentRevision = revision;
      reportedError = false;
    } catch (error) {
      if (!reportedError) console.warn("Tyrus dev could not refresh the page:", error);
      reportedError = true;
    }
    finally { polling = false; }
  };
  const hidden = () => typeof document !== "undefined" && document.hidden === true;
  poll();
  const pollWhileVisible = () => (hidden() ? Promise.resolve() : poll());
  window.setInterval(pollWhileVisible, 1000);
  if (typeof document !== "undefined" && typeof document.addEventListener === "function") {
    document.addEventListener("visibilitychange", pollWhileVisible);
  }
})();"#;

const DEV_INSPECTOR_HTML: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Tyrus Reactive Inspector</title></head><body><script src=\"/__tyrus/devtools.js\"></script></body></html>";

#[cfg(test)]
mod tests {
    use super::{
        DEV_INSPECTOR_HTML, DEV_INSPECTOR_SCRIPT, DEV_RELOAD_SCRIPT, dev_asset_revisions,
        dev_inspector_response, inject_inspector_script, resolve_dev_artifact,
        select_available_port,
    };
    use std::fs;
    use std::io::Write;
    use std::process::{Command, Stdio};

    #[test]
    fn inspector_script_is_inserted_before_body_end() {
        let html = inject_inspector_script(b"<html><body><main></main></body></html>".to_vec());
        let html = String::from_utf8(html).expect("HTML should remain UTF-8");
        assert!(
            html.contains("<main></main><script src=\"/__tyrus/dev-reload.js\"></script><script src=\"/__tyrus/devtools.js\"></script></body>")
        );
    }

    #[test]
    fn inspector_script_handles_documents_without_body_and_invalid_utf8() {
        assert_eq!(
            inject_inspector_script(b"<main></main>".to_vec()),
            b"<main></main><script src=\"/__tyrus/dev-reload.js\"></script><script src=\"/__tyrus/devtools.js\"></script>"
        );
        assert_eq!(inject_inspector_script(vec![0xff, 0xfe]), vec![0xff, 0xfe]);
    }

    #[test]
    fn standalone_inspector_and_script_are_unavailable_without_dev_instrumentation() {
        for path in [
            "__tyrus/inspector",
            "__tyrus/devtools.js",
            "__tyrus/dev-reload.js",
        ] {
            assert_eq!(
                dev_inspector_response(path, false).map(|response| response.0),
                Some(404)
            );
            assert_eq!(
                dev_inspector_response(path, true).map(|response| response.0),
                Some(200)
            );
        }
        assert!(dev_inspector_response("__tyrus/unknown", true).is_none());
        assert!(DEV_INSPECTOR_HTML.contains("/__tyrus/devtools.js"));
        assert!(DEV_INSPECTOR_HTML.contains("Tyrus Reactive Inspector"));
    }

    #[test]
    fn development_asset_revisions_track_built_javascript_and_css() {
        let root =
            std::env::temp_dir().join(format!("tyrus-asset-revisions-{}", std::process::id()));
        let js = root.join("target/web/app.js");
        let css = root.join("target/web/app.css");
        fs::create_dir_all(css.parent().expect("CSS should have a parent directory"))
            .expect("CSS directory should be created");
        fs::write(&js, "document.body.className='border-4';")
            .expect("initial JavaScript should be written");
        fs::write(&css, ".button{color:red}").expect("initial CSS should be written");
        let initial = dev_asset_revisions(&root).expect("initial revisions should exist");
        fs::write(&css, ".button{color:blue}").expect("updated CSS should be written");
        let css_updated = dev_asset_revisions(&root).expect("CSS revision should exist");
        assert_eq!(initial.js, css_updated.js);
        assert_ne!(initial.css, css_updated.css);
        fs::write(&js, "document.body.className='border-8';")
            .expect("updated JavaScript should be written");
        let js_updated = dev_asset_revisions(&root).expect("JavaScript revision should exist");
        assert_ne!(css_updated.js, js_updated.js);
        assert_eq!(css_updated.css, js_updated.css);
        fs::remove_dir_all(root).expect("temporary asset directory should be removed");
    }

    #[test]
    fn development_css_reload_script_is_valid_and_replaces_the_stylesheet_url() {
        assert!(DEV_RELOAD_SCRIPT.contains("/__tyrus/dev/revision"));
        assert!(DEV_RELOAD_SCRIPT.contains("currentStylesheet.href = nextUrl.href"));
        let harness = [
            r#"const initialLink = { href: "http://localhost:7140/target/web/app.css" };
const link = { href: "http://localhost:7140/target/web/app.css" };
let revision = { js: "entry", css: "first" };
let poll;
let stylesheets = [];
global.window = {
  __tyrusDevReloadInstalled: false,
  setInterval(callback) { poll = callback; return 1; }
};
global.document = { querySelectorAll() { return stylesheets; } };
global.fetch = async () => ({ ok: true, json: async () => revision });
"#,
            DEV_RELOAD_SCRIPT,
            r#"
(async () => {
  await new Promise(resolve => setImmediate(resolve));
  stylesheets = [initialLink];
  await poll();
  stylesheets = [link];
  revision = { js: "entry", css: "second" };
  await poll();
  await new Promise(resolve => setImmediate(resolve));
  if (!link.href.includes("__tyrus_dev=second")) {
    throw new Error(`stylesheet URL was not refreshed: ${link.href}`);
  }
})();
"#,
        ]
        .concat();
        let child = match Command::new("node")
            .args(["-e", &harness])
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
            Err(error) => panic!("failed to start Node.js: {error}"),
        };
        let output = child.wait_with_output().expect("Node.js should finish");
        assert!(
            output.status.success(),
            "reload script did not refresh the stylesheet: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn development_css_reload_script_reloads_when_the_stylesheet_link_is_missing() {
        let harness = [
            r#"let revision = { js: "entry", css: "first" };
let poll;
let reloads = 0;
global.window = {
  __tyrusDevReloadInstalled: false,
  location: { reload() { reloads += 1; } },
  setInterval(callback) { poll = callback; return 1; }
};
global.document = { querySelectorAll() { return []; } };
global.fetch = async () => ({ ok: true, json: async () => revision });
"#,
            DEV_RELOAD_SCRIPT,
            r#"
(async () => {
  await new Promise(resolve => setImmediate(resolve));
  revision = { js: "entry", css: "second" };
  await poll();
  if (reloads !== 1) throw new Error(`expected one fallback reload, got ${reloads}`);
})();
"#,
        ]
        .concat();
        let child = match Command::new("node")
            .args(["-e", &harness])
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
            Err(error) => panic!("failed to start Node.js: {error}"),
        };
        let output = child.wait_with_output().expect("Node.js should finish");
        assert!(
            output.status.success(),
            "reload fallback did not refresh the page: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn development_reload_script_refreshes_the_page_when_tailwind_classes_change() {
        let harness = [
            r#"const link = { href: "http://localhost:7140/target/web/app.css" };
let revision = { js: "border-4", css: "first" };
let poll;
let reloads = 0;
global.window = {
  __tyrusDevReloadInstalled: false,
  location: { reload() { reloads += 1; } },
  setInterval(callback) { poll = callback; return 1; }
};
global.document = { querySelectorAll() { return [link]; } };
global.fetch = async () => ({ ok: true, json: async () => revision });
"#,
            DEV_RELOAD_SCRIPT,
            r#"
(async () => {
  await new Promise(resolve => setImmediate(resolve));
  revision = { js: "border-8", css: "second" };
  await poll();
  if (reloads !== 1) throw new Error(`expected the app to reload, got ${reloads}`);
  if (link.href.includes("__tyrus_dev")) throw new Error("CSS changed before the app reloaded");
})();
"#,
        ]
        .concat();
        let child = match Command::new("node")
            .args(["-e", &harness])
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
            Err(error) => panic!("failed to start Node.js: {error}"),
        };
        let output = child.wait_with_output().expect("Node.js should finish");
        assert!(
            output.status.success(),
            "JavaScript changes did not refresh the page: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn development_reload_polls_each_second_and_pauses_while_the_tab_is_hidden() {
        let harness = [
            r#"let revision = { js: "first", css: "" };
let poll;
let interval;
let onVisibility;
let requests = 0;
let reloads = 0;
global.window = {
  __tyrusDevReloadInstalled: false,
  location: { reload() { reloads += 1; } },
  setInterval(callback, delay) { poll = callback; interval = delay; return 1; }
};
global.document = {
  hidden: false,
  querySelectorAll() { return []; },
  addEventListener(name, callback) { if (name === "visibilitychange") onVisibility = callback; }
};
global.fetch = async () => { requests += 1; return { ok: true, json: async () => revision }; };
"#,
            DEV_RELOAD_SCRIPT,
            r#"
(async () => {
  await new Promise(resolve => setImmediate(resolve));
  if (interval !== 1000) throw new Error(`expected a 1000 ms interval, got ${interval}`);
  const before = requests;
  document.hidden = true;
  await poll();
  if (requests !== before) throw new Error("a hidden tab must not poll");
  revision = { js: "second", css: "" };
  document.hidden = false;
  await onVisibility();
  if (requests !== before + 1) throw new Error("showing the tab must poll at once");
  if (reloads !== 1) throw new Error(`expected one reload, got ${reloads}`);
})();
"#,
        ]
        .concat();
        let child = match Command::new("node")
            .args(["-e", &harness])
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
            Err(error) => panic!("failed to start Node.js: {error}"),
        };
        let output = child.wait_with_output().expect("Node.js should finish");
        assert!(
            output.status.success(),
            "the reload polling contract failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn development_server_resolves_built_chunks_from_target_web() {
        let root = std::env::temp_dir().join(format!("tyrus-dev-server-{}", std::process::id()));
        let chunk_dir = root.join("target/web/chunks");
        fs::create_dir_all(&chunk_dir).expect("chunk directory should be created");
        let chunk = chunk_dir.join("Route-abc.js");
        fs::write(&chunk, "export const route = true;").expect("chunk should be written");
        assert_eq!(
            resolve_dev_artifact(&root, "chunks/Route-abc.js"),
            Some(chunk)
        );
        fs::remove_dir_all(root).expect("temporary server root should be removed");
    }

    #[test]
    fn development_server_selects_the_next_port_when_the_default_is_occupied() {
        let mut attempts = Vec::new();
        let (listener, selected_port) = select_available_port(7140, |port| {
            attempts.push(port);
            if port == 7140 {
                Err(std::io::Error::new(
                    std::io::ErrorKind::AddrInUse,
                    "occupied",
                ))
            } else {
                Ok(port)
            }
        })
        .unwrap();

        assert_eq!(attempts, [7140, 7141]);
        assert_eq!(selected_port, 7141);
        assert_eq!(listener, 7141);
    }

    #[test]
    fn inspector_panel_uses_isolated_safe_dom_and_valid_javascript() {
        assert!(DEV_INSPECTOR_SCRIPT.contains("attachShadow({ mode: \"closed\" })"));
        assert!(DEV_INSPECTOR_SCRIPT.contains("componentFilter"));
        assert!(DEV_INSPECTOR_SCRIPT.contains("routeFilter"));
        assert!(DEV_INSPECTOR_SCRIPT.contains("window.open(\"/__tyrus/inspector\""));
        assert!(DEV_INSPECTOR_SCRIPT.contains("runtimeWindow.__TYRUS_WEB_DEVTOOLS__"));
        assert!(!DEV_INSPECTOR_SCRIPT.contains("const toggle = document.createElement"));
        assert!(!DEV_INSPECTOR_SCRIPT.contains(".toggle{"));
        assert!(
            DEV_INSPECTOR_SCRIPT.contains("if (standalone) document.documentElement.append(host)")
        );
        assert!(DEV_INSPECTOR_SCRIPT.contains("item.location.file"));
        assert!(DEV_INSPECTOR_SCRIPT.contains("if (standalone)"));
        assert!(DEV_INSPECTOR_SCRIPT.contains("textContent = label"));
        assert!(!DEV_INSPECTOR_SCRIPT.contains("innerHTML"));
        assert!(DEV_INSPECTOR_HTML.contains("/__tyrus/devtools.js"));
        let mut child = match Command::new("node")
            .args(["--check"])
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
            Err(error) => panic!("failed to start Node.js: {error}"),
        };
        child
            .stdin
            .take()
            .expect("stdin should be available")
            .write_all(DEV_INSPECTOR_SCRIPT.as_bytes())
            .expect("inspector script should be written");
        let output = child.wait_with_output().expect("Node.js should finish");
        assert!(
            output.status.success(),
            "inspector script syntax failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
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
        "json" | "map" => "application/json; charset=utf-8",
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
