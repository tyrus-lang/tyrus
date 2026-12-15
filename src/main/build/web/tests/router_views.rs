use super::*;

/// A minimal DOM, `window` and `history` for running the router outside a browser.
pub(super) const ROUTER_DOM_HARNESS: &str = r##"function makeNode(nodeType, name, value) {
  return {
    nodeType,
    tagName: name,
    nodeValue: value,
    children: [],
    parentNode: null,
    style: {},
    setAttribute() {},
    appendChild(node) {
      if (node.parentNode) node.parentNode.removeChild(node);
      this.children.push(node);
      node.parentNode = this;
      return node;
    },
    replaceChild(next, previous) {
      const index = this.children.indexOf(previous);
      if (index < 0) throw new Error("child not found");
      if (next.parentNode) next.parentNode.removeChild(next);
      this.children[index] = next;
      previous.parentNode = null;
      next.parentNode = this;
      return previous;
    },
    removeChild(node) {
      const index = this.children.indexOf(node);
      if (index >= 0) this.children.splice(index, 1);
      node.parentNode = null;
      return node;
    },
    replaceChildren(...nodes) {
      for (const node of this.children) node.parentNode = null;
      this.children = [];
      for (const node of nodes) this.appendChild(node);
    },
    get textContent() { return this.nodeType === 3 ? this.nodeValue : this.children.map(child => child.textContent).join(""); }
  };
}
const app = makeNode(1, "main");
const secondApp = makeNode(1, "main");
const window = {
  location: { hash: "", pathname: "/app/first", protocol: "http:", origin: "http://localhost", search: "", href: "http://localhost/app/first" },
  listeners: new Map(),
  addEventListener(name, callback) { this.listeners.set(name, callback); },
  removeEventListener(name, callback) { if (this.listeners.get(name) === callback) this.listeners.delete(name); },
  dispatchEvent(event) { const callback = this.listeners.get(event.type); if (callback) callback(event); }
};
const historyEntries = ["/app/first"];
let historyIndex = 0;
const applyHistoryPath = (path) => {
  const url = new URL(path, "http://localhost");
  Object.assign(window.location, { pathname: url.pathname, search: url.search, hash: url.hash, href: url.toString() });
};
window.history = {
  pushState(_state, _title, path) {
    historyEntries.splice(historyIndex + 1);
    historyEntries.push(path);
    historyIndex++;
    applyHistoryPath(path);
  },
  back() { if (historyIndex > 0) { historyIndex--; applyHistoryPath(historyEntries[historyIndex]); window.dispatchEvent({ type: "popstate" }); } },
  forward() { if (historyIndex + 1 < historyEntries.length) { historyIndex++; applyHistoryPath(historyEntries[historyIndex]); window.dispatchEvent({ type: "popstate" }); } }
};
const document = {
  querySelector(selector) { return selector === "#app" ? app : (selector === "#second" ? secondApp : null); },
  createElement(name) { return makeNode(1, name); },
  createTextNode(value) { return makeNode(3, null, value); }
};
"##;

#[test]
fn router_views_read_the_current_route_and_stay_reactive() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"{ROUTER_DOM_HARNESS}
{WEB_RUNTIME_PREAMBLE}
let propsSeen = "";
const TaskRoute = (props) => {{ propsSeen = props.params["taskId"] + ":" + props.params.get("orgId") + ":" + props.params.size; return h("span", {{}}, "task"); }};
const routeTree = Routes({{}}, [Route({{ path: "/orgs/:orgId/tasks/:taskId", component: TaskRoute }}, [])]);
const unmount = mount("#app", h(Router, {{}}, routeTree));
navigate("/orgs/acme/tasks/7");
const routeView = params();
const routeLocation = location();
const readsCurrentRoute = routeView["orgId"] === "acme" && routeView.get("taskId") === "7" && routeView.has("orgId") && !routeView.has("missing") && routeView.size === 2 && routeLocation.pathname === "/orgs/acme/tasks/7";
let observed = "";
const stop = createRoot((dispose) => {{ effect(() => {{ observed = routeLocation.pathname + "|" + (routeView["taskId"] ?? "none"); }}); return dispose; }});
navigate("/orgs/acme/tasks/8");
const reactive = observed === "/orgs/acme/tasks/8|8";
stop();
unmount();
console.log(JSON.stringify({{ readsCurrentRoute, reactive, propsSeen }}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r#"{"readsCurrentRoute":true,"reactive":true,"propsSeen":"8:acme:2"}"#
    );
}
