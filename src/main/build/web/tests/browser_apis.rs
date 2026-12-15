use super::*;

#[test]
fn effects_refresh_dependencies_and_dispose_owned_cleanups() {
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
        r#"{WEB_RUNTIME_PREAMBLE}
const [chooseLeft, setChooseLeft] = signal(true);
const [left, setLeft] = signal(1);
const [right, setRight] = signal(10);
const [callback, setCallback] = signal(() => "initial");
const [rootInput, setRootInput] = signal(0);
const [computedInput, setComputedInput] = signal(1);
let computedRuns = 0;
const doubled = computed(() => {{ computedRuns += 1; return computedInput() * 2; }});
const computedRunsAfterCreate = computedRuns;
let rootEffectRuns = 0;
const disposeRootProbe = effect(() => {{
    rootEffectRuns += 1;
    createRoot(() => rootInput());
}});
const seen = [];
const cleaned = [];
const returnedCleanups = [];
let disposedSignal;
const dispose = createRoot((dispose) => {{
    [disposedSignal] = signal("owned");
    effect(() => {{
        const value = chooseLeft() ? left() : right();
        seen.push(value);
        onCleanup(() => cleaned.push(value));
        return () => returnedCleanups.push(value);
    }});
    return dispose;
}});
setLeft(2);
setChooseLeft(false);
setLeft(3);
setRight(11);
dispose();
dispose();
setRight(12);
setRootInput(1);
setComputedInput(2);
const computedRunsAfterUpdate = computedRuns;
disposeRootProbe();
setSignalValue(setCallback, () => "stored");
console.log(JSON.stringify({{ seen, cleaned, returnedCleanups, callback: callback()(), registryReleased: !__tyrus_signal_registry.has(disposedSignal), rootEffectRuns, computedRunsAfterCreate, computedRunsAfterUpdate, computedValue: doubled() }}));
"#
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
        r#"{"seen":[1,2,10,11],"cleaned":[1,2,10,11],"returnedCleanups":[1,2,10,11],"callback":"stored","registryReleased":true,"rootEffectRuns":1,"computedRunsAfterCreate":1,"computedRunsAfterUpdate":2,"computedValue":4}"#
    );
}

#[test]
fn reactive_aliases_stores_context_history_and_state_machine_keep_their_contracts() {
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
        r#"{WEB_RUNTIME_PREAMBLE}
const [count, setCount] = createSignal(1);
const doubled = createMemo(() => count() * 2);
const observed = [];
const dispose = createEffect(() => observed.push(doubled()));
setCount(2);
dispose();
setCount(3);
const [store, updateStore] = createStore({{ first: 1, second: 2, nested: {{ label: "initial" }}, values: [1, 2] }});
const storeValues = [];
const disposeStore = createEffect(() => storeValues.push(`${{store.first}}:${{store.nested.label}}:${{store.values.length}}`));
store.nested.label = "updated";
store.values.push(3);
updateStore({{ second: 4, third: 5 }});
const [context, setContext] = createContext("outside");
const contextValues = [];
const disposeContext = createEffect(() => contextValues.push(context()));
setContext("inside");
disposeStore();
disposeContext();
store.nested.label = "after-disposal";
setContext("after-disposal");
const [history, setHistory, undo, redo, canUndo, canRedo] = createSignalHistory("a", 3);
setHistory("b");
setHistory("c");
undo();
const afterUndo = history();
redo();
const afterRedo = history();
const machine = createMachine(JSON.stringify({{
  initial: "idle",
  states: {{ idle: {{ on: {{ START: "running" }} }}, running: {{ on: {{ STOP: "idle" }} }} }}
}}));
const machineResults = [machine("UNKNOWN"), machine("START"), machine("STOP")];
const [snapA, setSnapA] = signal("before");
const [snapB, setSnapB] = signal(10);
const snapshot = serializeSignalSnapshot();
setSnapA("after");
setSnapB(20);
restoreSignalSnapshot(snapshot);
let primitiveStoreRejected = false;
let classStoreRejected = false;
try {{ createStore("invalid"); }} catch {{ primitiveStoreRejected = true; }}
try {{ createStore(new Date()); }} catch {{ classStoreRejected = true; }}
const [safeStore] = createStore({{}});
safeStore["__proto__"] = {{ polluted: true }};
const prototypeSafe = Object.getPrototypeOf(safeStore).polluted !== true
    && !Reflect.setPrototypeOf(safeStore, {{ polluted: true }});
console.log(JSON.stringify({{
  observed, doubled: doubled(), store: {{ first: store.first, second: store.second, third: store.third, nested: store.nested.label, values: store.values }}, storeValues, contextValues, context: context(), afterUndo, afterRedo,
  canUndo: canUndo(), canRedo: canRedo(), machineResults, snapA: snapA(), snapB: snapB(), primitiveStoreRejected, classStoreRejected, prototypeSafe
}}));
"#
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
        r#"{"observed":[2,4],"doubled":6,"store":{"first":1,"second":4,"third":5,"nested":"after-disposal","values":[1,2,3]},"storeValues":["1:initial:2","1:updated:2","1:updated:3","1:updated:3"],"contextValues":["outside","inside"],"context":"after-disposal","afterUndo":"b","afterRedo":"c","canUndo":true,"canRedo":false,"machineResults":["idle","running","idle"],"snapA":"before","snapB":10,"primitiveStoreRejected":true,"classStoreRejected":true,"prototypeSafe":true}"#
    );
}

#[test]
fn interaction_helpers_sync_and_release_browser_listeners_and_channels() {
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
        r##"const listeners = new Map();
const record = (target, event, callback) => {{
  const key = `${{target}}:${{event}}`;
  if (!listeners.has(key)) listeners.set(key, new Set());
  listeners.get(key).add(callback);
}};
const remove = (target, event, callback) => listeners.get(`${{target}}:${{event}}`)?.delete(callback);
const dispatch = (target, event, value = {{}}) => {{
  for (const callback of Array.from(listeners.get(`${{target}}:${{event}}`) || [])) callback(value);
}};
const element = {{
  addEventListener(event, callback) {{ record("element", event, callback); }},
  removeEventListener(event, callback) {{ remove("element", event, callback); }},
  contains(target) {{ return target === "inside"; }}
}};
const document = {{
  querySelector(selector) {{ return selector === "#target" ? element : null; }},
  addEventListener(event, callback) {{ record("document", event, callback); }},
  removeEventListener(event, callback) {{ remove("document", event, callback); }}
}};
const window = {{
  addEventListener(event, callback) {{ record("window", event, callback); }},
  removeEventListener(event, callback) {{ remove("window", event, callback); }}
}};
const stored = new Map();
stored.set("state", "persisted");
const localStorage = {{ getItem(key) {{ return stored.has(key) ? stored.get(key) : null; }}, setItem(key, value) {{ stored.set(key, value); }} }};
const channels = [];
class BroadcastChannelMock {{
  constructor(name) {{ this.name = name; this.closed = false; channels.push(this); }}
  postMessage(data) {{ this.sent = data; }}
  close() {{ this.closed = true; }}
}}
const BroadcastChannel = BroadcastChannelMock;
window.location = {{ hash: "", pathname: "/", protocol: "http:" }};
{WEB_RUNTIME_PREAMBLE}
let outside = 0;
let enter = 0;
let leave = 0;
let hotkeys = 0;
let synchronized = [];
let updateSync;
const dispose = createRoot((disposeRoot) => {{
  onClickOutside("#target", () => outside++);
  onHover("#target", () => enter++, () => leave++);
  createHotkeys("ctrl+shift+k", () => hotkeys++);
  updateSync = createSyncedStore("state", "initial", (value) => synchronized.push(value));
  return disposeRoot;
}});
dispatch("document", "pointerdown", {{ target: "inside" }});
dispatch("document", "pointerdown", {{ target: "outside" }});
dispatch("element", "mouseenter");
dispatch("element", "mouseleave");
let prevented = 0;
dispatch("window", "keydown", {{ key: "k", ctrlKey: true, metaKey: false, altKey: false, shiftKey: true, preventDefault() {{ prevented++; }} }});
updateSync("next");
channels[0].onmessage({{ data: "channel" }});
dispatch("window", "storage", {{ key: "state", newValue: "storage" }});
dispose();
dispose();
updateSync("ignored");
channels[0].onmessage({{ data: "late" }});
dispatch("document", "pointerdown", {{ target: "outside" }});
dispatch("element", "mouseenter");
dispatch("window", "keydown", {{ key: "k", ctrlKey: true, metaKey: false, altKey: false, shiftKey: true, preventDefault() {{ prevented++; }} }});
dispatch("window", "storage", {{ key: "state", newValue: "late storage" }});
console.log(JSON.stringify({{
  outside, enter, leave, hotkeys, prevented, synchronized, stored: stored.get("state"),
  posted: channels[0].sent, channelClosed: channels[0].closed,
  listenersReleased: Array.from(listeners.values()).every((callbacks) => callbacks.size === 0)
}}));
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
        r#"{"outside":1,"enter":1,"leave":1,"hotkeys":1,"prevented":1,"synchronized":["persisted","next","channel","storage"],"stored":"next","posted":"next","channelClosed":true,"listenersReleased":true}"#
    );
}

#[test]
fn media_dialog_blob_download_and_visual_helpers_apply_and_clean_up_changes() {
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
        r##"const classes = new Set();
const image = {{ src: "", attributes: {{ "data-src": "/photo.webp" }}, getAttribute(name) {{ return this.attributes[name] || ""; }}, removeAttribute(name) {{ delete this.attributes[name]; }} }};
let observerCallback;
let observerDisconnected = false;
class IntersectionObserverMock {{
  constructor(callback) {{ observerCallback = callback; }}
  observe(target) {{ this.target = target; }}
  unobserve(target) {{ this.unobserved = target; }}
  disconnect() {{ observerDisconnected = true; }}
}}
const dialog = {{ open: false, showModal() {{ this.open = true; }}, close() {{ this.open = false; }} }};
const link = {{ href: "", rel: "" }};
const anchor = {{ href: "", download: "", click() {{ this.clicked = true; }} }};
const body = {{ children: [], appendChild(node) {{ this.children.push(node); }}, removeChild(node) {{ this.children.splice(this.children.indexOf(node), 1); }} }};
const element = {{ classList: {{ add(...names) {{ names.forEach((name) => classes.add(name)); }}, remove(...names) {{ names.forEach((name) => classes.delete(name)); }} }} }};
const document = {{
  body, head: {{ appendChild(node) {{ this.link = node; }} }},
  querySelector(selector) {{ return selector === "#dialog" ? dialog : selector.includes("icon") ? link : null; }},
  querySelectorAll(selector) {{ return selector === "img[data-src]" ? [image] : selector === ".skeleton" ? [element] : []; }},
  createElement(tag) {{ return tag === "a" ? anchor : {{ rel: "", href: "" }}; }}
}};
const observerWindow = globalThis.IntersectionObserver;
globalThis.IntersectionObserver = IntersectionObserverMock;
const revoked = [];
const URL = {{ createObjectURL(blob) {{ return `blob:test:${{blob.size}}:${{blob.type}}`; }}, revokeObjectURL(value) {{ revoked.push(value); }} }};
{WEB_RUNTIME_PREAMBLE}
const disposeLazy = createLazyImage("img[data-src]", "/placeholder.png");
observerCallback([{{ isIntersecting: false, target: image }}, {{ isIntersecting: true, target: image }}], {{ unobserve(target) {{ image.wasUnobserved = target === image; }} }});
showModalDialog("#dialog");
const openAfterShow = isModalDialogOpen("#dialog");
closeModalDialog("#dialog");
const openAfterClose = isModalDialogOpen("#dialog");
const disposeSkeleton = createSkeleton(".skeleton", "pulse");
const skeletonClasses = Array.from(classes).sort();
disposeSkeleton();
setDocumentFavicon("/icon.svg");
downloadBlob("hello", "hello.txt", "text/plain");
const generatedBlobUrl = createBlobUrl("world", "text/plain");
revokeBlobUrl(generatedBlobUrl);
createDynamicFavicon("https://example.test/favicon.svg");
disposeLazy();
console.log(JSON.stringify({{
  imageSrc: image.src, lazyAttributeRemoved: !("data-src" in image.attributes), imageWasUnobserved: image.wasUnobserved,
  observerDisconnected, openAfterShow, openAfterClose, skeletonClasses, skeletonCleared: classes.size === 0,
  favicon: link.href, generatedBlobUrl, downloaded: anchor.clicked && anchor.download === "hello.txt" && anchor.href === "blob:test:5:text/plain",
  revoked
}}));
globalThis.IntersectionObserver = observerWindow;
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
        r#"{"imageSrc":"/photo.webp","lazyAttributeRemoved":true,"imageWasUnobserved":true,"observerDisconnected":true,"openAfterShow":true,"openAfterClose":false,"skeletonClasses":["tyrus-skeleton","tyrus-skeleton-pulse"],"skeletonCleared":true,"favicon":"https://example.test/favicon.svg","generatedBlobUrl":"blob:test:5:text/plain","downloaded":true,"revoked":["blob:test:5:text/plain","blob:test:5:text/plain"]}"#
    );
}

#[test]
fn batch_untrack_watch_and_previous_control_dependency_tracking() {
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
        r#"{WEB_RUNTIME_PREAMBLE}
const [left, setLeft] = signal(1);
const [right, setRight] = signal(10);
const runs = [];
effect(() => runs.push([left(), untrack(() => right())]));
setRight(11);
batch(() => {{ setLeft(2); setRight(12); setLeft(3); }});
const [watched, setWatched] = signal("first");
const changes = [];
watch(watched, (value, previous) => changes.push([value, previous]));
setWatched("second");
setWatched("third");
const [current, setCurrent] = signal(4);
const previous = createPrevious(current);
const initialPrevious = previous();
setCurrent(5);
const afterOneChange = previous();
setCurrent(9);
const afterTwoChanges = previous();
console.log(JSON.stringify({{ runs, changes, initialPrevious, afterOneChange, afterTwoChanges }}));
"#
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
        r#"{"runs":[[1,10],[3,12]],"changes":[["second","first"],["third","second"]],"initialPrevious":4,"afterOneChange":4,"afterTwoChanges":5}"#
    );
}

#[test]
fn viewport_selection_form_and_scrolling_helpers_report_and_restore_browser_state() {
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
        r##"const viewportScrolls = [];
const selection = {{ toString() {{ return "selected text"; }}, clearCount: 0, removeAllRanges() {{ this.clearCount++; }} }};
const window = {{
  innerWidth: 1280, innerHeight: 720, scrollX: 14, scrollY: 25,
  location: {{ hash: "", pathname: "/", protocol: "http:" }},
  getSelection() {{ return selection; }},
  scrollTo(options) {{ viewportScrolls.push(options); }}
}};
const elementScrolls = [];
const elementViews = [];
const target = {{
  scrollTo(options) {{ elementScrolls.push(options); }},
  scrollIntoView(options) {{ elementViews.push(options); }}
}};
const form = {{ resets: 0, reset() {{ this.resets++; }} }};
const body = {{
  style: {{ overflow: "auto", paddingRight: "2px" }}, scrollHeight: 800,
  appendChild(node) {{ this.lastAppended = node; }}
}};
let createdElements = 0;
const document = {{
  body, documentElement: {{ clientWidth: 1260, scrollHeight: 900 }}, pointerLockElement: null,
  querySelector(selector) {{ return selector === "#target" ? target : selector === "#form" ? form : null; }},
  createElement() {{
    const offsetWidth = createdElements++ === 0 ? 30 : 15;
    return {{ style: {{}}, offsetWidth, appendChild(inner) {{ this.inner = inner; }}, remove() {{ this.removed = true; }} }};
  }}
}};
const navigator = {{ hardwareConcurrency: 0 }};
{WEB_RUNTIME_PREAMBLE}
const viewport = [windowWidth(), windowHeight(), windowScrollX(), windowScrollY()];
const unknownCpuCores = getDeviceCpuCores();
navigator.hardwareConcurrency = 12;
const knownCpuCores = getDeviceCpuCores();
const selectedText = getSelectionText();
clearSelection();
resetForm("#form");
scrollToTop();
scrollToBottom();
scrollIntoView("#target", true);
scrollIntoViewSmooth("#target", "center");
createScrollToOffset("#target", 24, 12, true);
createSmoothScrollTop(false);
createSmoothScrollBottom(true);
lockScroll();
const lockedStyle = {{ overflow: body.style.overflow, paddingRight: body.style.paddingRight }};
unlockScroll();
document.pointerLockElement = target;
const pointerLockActive = isPointerLockActive();
const scrollbarWidth = getScrollbarWidth();
const refreshRateFallback = await getDisplayRefreshRate();
console.log(JSON.stringify({{
  viewport, unknownCpuCores, knownCpuCores, selectedText, selectionClearCount: selection.clearCount,
  formResetCount: form.resets, viewportScrolls, elementScrolls, elementViews, lockedStyle,
  restoredStyle: {{ overflow: body.style.overflow, paddingRight: body.style.paddingRight }},
  pointerLockActive, scrollbarWidth, refreshRateFallback
}}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(actual["viewport"], serde_json::json!([1280, 720, 14, 25]));
    assert_eq!(actual["unknownCpuCores"], 0);
    assert_eq!(actual["knownCpuCores"], 12);
    assert_eq!(actual["selectedText"], "selected text");
    assert_eq!(actual["selectionClearCount"], 1);
    assert_eq!(actual["formResetCount"], 1);
    assert_eq!(
        actual["viewportScrolls"],
        serde_json::json!([
            {"top": 0, "behavior": "smooth"},
            {"top": 800, "behavior": "smooth"},
            {"top": 0, "behavior": "auto"},
            {"top": 900, "behavior": "smooth"}
        ])
    );
    assert_eq!(
        actual["elementScrolls"],
        serde_json::json!([
            {"top": 24, "left": 12, "behavior": "smooth"}
        ])
    );
    assert_eq!(
        actual["elementViews"],
        serde_json::json!([
            {"behavior": "smooth"},
            {"behavior": "smooth", "block": "center"}
        ])
    );
    assert_eq!(
        actual["lockedStyle"],
        serde_json::json!({"overflow": "hidden", "paddingRight": "20px"})
    );
    assert_eq!(
        actual["restoredStyle"],
        serde_json::json!({"overflow": "auto", "paddingRight": "2px"})
    );
    assert_eq!(actual["pointerLockActive"], true);
    assert_eq!(actual["scrollbarWidth"], 15);
    assert_eq!(actual["refreshRateFallback"], 60);
}

#[test]
fn adaptive_rate_respects_battery_state_and_stops_after_late_async_resolution() {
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
        r#"const timers = new Map();
const cleared = [];
let nextTimer = 1;
const window = {{
  location: {{ hash: "", pathname: "/", protocol: "http:" }},
  setTimeout(callback, delay) {{ const id = nextTimer++; timers.set(id, {{ callback, delay }}); return id; }},
  clearTimeout(id) {{ cleared.push(id); timers.delete(id); }}
}};
let resolveBattery;
const navigator = {{ getBattery() {{ return new Promise((resolve) => {{ resolveBattery = resolve; }}); }} }};
{WEB_RUNTIME_PREAMBLE}
let firstTicks = 0;
const stopLate = createAdaptiveRate(1000, () => firstTicks++);
const firstTimer = timers.get(1);
timers.delete(1);
firstTimer.callback();
stopLate();
resolveBattery({{ charging: false, level: 0.1 }});
await Promise.resolve();
await Promise.resolve();
const timersAfterLateBattery = timers.size;
navigator.getBattery = async () => ({{ charging: false, level: 0.1 }});
let lowBatteryTicks = 0;
const stopLowBattery = createAdaptiveRate(1000, () => lowBatteryTicks++);
const secondTimer = timers.get(2);
timers.delete(2);
secondTimer.callback();
await Promise.resolve();
const adjustedDelay = Array.from(timers.values())[0].delay;
stopLowBattery();
console.log(JSON.stringify({{ firstTicks, timersAfterLateBattery, lowBatteryTicks, adjustedDelay, cleared }}));
"#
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
        r#"{"firstTicks":1,"timersAfterLateBattery":0,"lowBatteryTicks":1,"adjustedDelay":2500,"cleared":[1,3]}"#
    );
}

#[test]
fn browser_announcements_speech_clipboard_unload_visibility_and_broadcast_work() {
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
        r##"const listeners = new Map();
const add = (target, event, callback) => {{
  const key = `${{target}}:${{event}}`;
  if (!listeners.has(key)) listeners.set(key, new Set());
  listeners.get(key).add(callback);
}};
const remove = (target, event, callback) => listeners.get(`${{target}}:${{event}}`)?.delete(callback);
const dispatch = (target, event, value = {{}}) => {{
  for (const callback of Array.from(listeners.get(`${{target}}:${{event}}`) || [])) callback(value);
}};
const window = {{
  location: {{ hash: "", pathname: "/", protocol: "http:" }},
  addEventListener(event, callback) {{ add("window", event, callback); }},
  removeEventListener(event, callback) {{ remove("window", event, callback); }},
  speechSynthesis: {{ spoken: [], canceled: 0, getVoices() {{ return [{{ name: "Voice A" }}, {{ name: "Voice B" }}]; }}, speak(utterance) {{ this.spoken.push({{ text: utterance.text, lang: utterance.lang, pitch: utterance.pitch, rate: utterance.rate }}); }}, cancel() {{ this.canceled++; }} }}
}};
class SpeechSynthesisUtterance {{ constructor(text) {{ this.text = text; }} }}
const channels = [];
class BroadcastChannelMock {{
  constructor(name) {{ this.name = name; this.listeners = new Set(); this.sent = []; channels.push(this); }}
  postMessage(data) {{ this.sent.push(data); }}
  addEventListener(event, callback) {{ if (event === "message") this.listeners.add(callback); }}
  removeEventListener(event, callback) {{ if (event === "message") this.listeners.delete(callback); }}
  dispatch(data) {{ for (const callback of Array.from(this.listeners)) callback({{ data }}); }}
}}
const BroadcastChannel = BroadcastChannelMock;
const writtenClipboard = [];
const navigator = {{ clipboard: {{ async writeText(value) {{ writtenClipboard.push(value); }} }} }};
const liveRegions = new Map();
const body = {{ appendChild(node) {{ liveRegions.set(node.id, node); }} }};
const document = {{
  hidden: false, body,
  addEventListener(event, callback) {{ add("document", event, callback); }},
  removeEventListener(event, callback) {{ remove("document", event, callback); }},
  getElementById(id) {{ return liveRegions.get(id) || null; }},
  createElement() {{ return {{ style: {{}}, attributes: {{}}, setAttribute(key, value) {{ this.attributes[key] = value; }}, textContent: "" }}; }},
  querySelector(selector) {{ return selector === "#copy" ? {{ textContent: "copy me" }} : null; }}
}};
{WEB_RUNTIME_PREAMBLE}
announce("first");
announce("ready");
speak("hello");
speakText("bonjour", "fr-FR", 1.2, 0.8);
const voices = getSpeechVoices();
cancelSpeech();
broadcastPost("events", 42);
const seenBroadcast = [];
let pasted = "";
let dirty = true;
let unloadPrevented = 0;
const visibility = [];
let shortcutCount = 0;
const dispose = createRoot((disposeRoot) => {{
  broadcastSubscribe("events", (message) => seenBroadcast.push(message));
  createClipboardListener((value) => pasted = value);
  createBeforeUnloadPrompt("Leave site?", () => dirty);
  createPageVisibilityTracker(() => visibility.push("visible"), () => visibility.push("hidden"));
  onShortcut("ctrl+shift+p", () => shortcutCount++);
  return disposeRoot;
}});
channels[0].dispatch("before disposal");
dispatch("window", "paste", {{ clipboardData: {{ getData() {{ return "pasted text"; }} }} }});
const unloadEvent = {{ preventDefault() {{ unloadPrevented++; }} }};
dispatch("window", "beforeunload", unloadEvent);
dirty = false;
const cleanUnload = {{ preventDefault() {{ unloadPrevented++; }} }};
dispatch("window", "beforeunload", cleanUnload);
document.hidden = true;
dispatch("document", "visibilitychange");
document.hidden = false;
dispatch("document", "visibilitychange");
let preventedShortcut = 0;
dispatch("window", "keydown", {{ key: "p", ctrlKey: true, shiftKey: true, altKey: false, metaKey: false, preventDefault() {{ preventedShortcut++; }} }});
const copied = await copyElementText("#copy");
const missingCopy = await copyElementText("#missing");
dispose();
channels[0].dispatch("after disposal");
dispatch("window", "paste", {{ clipboardData: {{ getData() {{ return "late paste"; }} }} }});
dispatch("document", "visibilitychange");
console.log(JSON.stringify({{
  announcement: liveRegions.get("__tyrus_live_region").textContent,
  liveRegionAttributes: liveRegions.get("__tyrus_live_region").attributes,
  spoken: window.speechSynthesis.spoken, canceledSpeech: window.speechSynthesis.canceled,
  voices, broadcastSent: channels[0].sent, seenBroadcast, pasted, copied, missingCopy, writtenClipboard,
  dirtyUnloadReturn: unloadEvent.returnValue, unloadPrevented, visibility, shortcutCount,
  preventedShortcut, listenersReleased: Array.from(listeners.values()).every((callbacks) => callbacks.size === 0)
}}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(actual["announcement"], "ready");
    assert_eq!(actual["liveRegionAttributes"]["aria-live"], "polite");
    assert_eq!(actual["liveRegionAttributes"]["aria-atomic"], "true");
    assert_eq!(actual["spoken"].as_array().unwrap().len(), 2);
    assert_eq!(actual["spoken"][0]["text"], "hello");
    assert_eq!(actual["spoken"][1]["lang"], "fr-FR");
    assert_eq!(actual["spoken"][1]["pitch"], 1.2);
    assert_eq!(actual["spoken"][1]["rate"], 0.8);
    assert_eq!(actual["canceledSpeech"], 1);
    assert_eq!(actual["voices"], serde_json::json!(["Voice A", "Voice B"]));
    assert_eq!(actual["broadcastSent"], serde_json::json!(["42"]));
    assert_eq!(
        actual["seenBroadcast"],
        serde_json::json!(["before disposal"])
    );
    assert_eq!(actual["pasted"], "pasted text");
    assert_eq!(
        actual["copied"],
        serde_json::json!({"tag": 0, "value": true})
    );
    assert_eq!(actual["missingCopy"]["tag"], 1);
    assert_eq!(
        actual["missingCopy"]["error"]["code"],
        "ERR_WEB_CLIPBOARD_ELEMENT_NOT_FOUND"
    );
    assert_eq!(actual["writtenClipboard"], serde_json::json!(["copy me"]));
    assert_eq!(actual["dirtyUnloadReturn"], "Leave site?");
    assert_eq!(actual["unloadPrevented"], 1);
    assert_eq!(
        actual["visibility"],
        serde_json::json!(["hidden", "visible"])
    );
    assert_eq!(actual["shortcutCount"], 1);
    assert_eq!(actual["preventedShortcut"], 1);
    assert_eq!(actual["listenersReleased"], true);
}

#[test]
fn wasm_loader_resolves_asset_paths_and_exposes_clean_export_aliases() {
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
        r##"const u32 = (input) => {{
  let value = input >>> 0;
  const bytes = [];
  do {{
    let byte = value & 0x7f;
    value >>>= 7;
    if (value !== 0) byte |= 0x80;
    bytes.push(byte);
  }} while (value !== 0);
  return bytes;
}};
const vector = (items) => [...u32(items.length), ...items.flat()];
const section = (id, payload) => [id, ...u32(payload.length), ...payload];
const exportName = Array.from(new TextEncoder().encode("__tyrus_module_0_fib"));
const body = [0x00, 0x41, 0x2a, 0x0b];
const wasmBytes = new Uint8Array([
  0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
  ...section(1, vector([[0x60, 0x00, 0x01, 0x7f]])),
  ...section(3, vector([[0x00]])),
  ...section(7, vector([[...u32(exportName.length), ...exportName, 0x00, 0x00]])),
  ...section(10, vector([[...u32(body.length), ...body]]))
]);
const requested = [];
const originalFetch = globalThis.fetch;
const originalInstantiate = WebAssembly.instantiate;
let capturedImports;
WebAssembly.instantiate = (bytes, imports) => {{
  if (imports.env.custom_import === 7) capturedImports = imports;
  return originalInstantiate(bytes, imports);
}};
globalThis.fetch = async (url) => {{
  requested.push(String(url));
  return {{ ok: true, status: 200, arrayBuffer: async () => wasmBytes.buffer }};
}};
const window = {{ location: {{ hash: "", pathname: "/", protocol: "http:" }} }};
{WEB_RUNTIME_PREAMBLE}
const module = await loadWasm("math");
const relativeModule = await loadWasm("./math.wasm");
await loadWasm("math", {{ env: {{ custom_import: 7 }}, custom: {{ value: true }} }});
globalThis.fetch = async () => ({{ ok: false, status: 404 }});
const missingModule = await loadWasm("missing");
globalThis.fetch = async () => {{ throw new TypeError("offline"); }};
const offlineModule = await loadWasm("offline");
globalThis.fetch = async () => {{ const error = new Error("aborted"); error.name = "AbortError"; throw error; }};
const abortedModule = await loadWasm("aborted");
globalThis.fetch = async () => ({{ ok: true, status: 200, arrayBuffer: async () => new Uint8Array([1, 2, 3]).buffer }});
const invalidModule = await loadWasm("invalid");
const invalidUrlModule = await loadWasm("");
globalThis.fetch = undefined;
const unsupportedModule = await loadWasm("unsupported");
globalThis.fetch = originalFetch;
WebAssembly.instantiate = originalInstantiate;
console.log(JSON.stringify({{
  requested, resultTag: module.tag, cleanedCall: module.value.fib(), rawCall: module.value.__tyrus_module_0_fib(),
  relativeTag: relativeModule.tag, relativeCall: relativeModule.value.fib(), originalExportRetained: typeof module.value.__tyrus_module_0_fib === "function",
  missingCode: missingModule.error.code, offlineCode: offlineModule.error.code, abortedCode: abortedModule.error.code,
  invalidCode: invalidModule.error.code, invalidUrlCode: invalidUrlModule.error.code, unsupportedCode: unsupportedModule.error.code,
  defaultPanicImport: typeof capturedImports.env.tyrus_panic === "function", customEnvImport: capturedImports.env.custom_import,
  customRootImport: capturedImports.custom.value
}}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(
        actual["requested"],
        serde_json::json!([
            "/public/wasm/math.wasm",
            "/math.wasm",
            "/public/wasm/math.wasm"
        ])
    );
    assert_eq!(actual["resultTag"], 0);
    assert_eq!(actual["cleanedCall"], 42);
    assert_eq!(actual["rawCall"], 42);
    assert_eq!(actual["relativeTag"], 0);
    assert_eq!(actual["relativeCall"], 42);
    assert_eq!(actual["originalExportRetained"], true);
    assert_eq!(actual["missingCode"], "ERR_WEB_WASM_HTTP_ERROR");
    assert_eq!(actual["offlineCode"], "ERR_WEB_WASM_FETCH_FAILED");
    assert_eq!(actual["abortedCode"], "ERR_WEB_WASM_ABORTED");
    assert_eq!(actual["invalidCode"], "ERR_WEB_WASM_INSTANTIATION_FAILED");
    assert_eq!(actual["invalidUrlCode"], "ERR_WEB_WASM_INVALID_URL");
    assert_eq!(actual["unsupportedCode"], "ERR_WEB_WASM_UNSUPPORTED");
    assert_eq!(actual["defaultPanicImport"], true);
    assert_eq!(actual["customEnvImport"], 7);
    assert_eq!(actual["customRootImport"], true);
}

#[test]
fn geolocation_orientation_crypto_fonts_and_media_capabilities_follow_browser_state() {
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
        r##"const secureFields = [{{ value: "secret", textContent: "private" }}, {{ textContent: "sensitive" }}];
const fontsAdded = [];
const document = {{
  pictureInPictureEnabled: true, pictureInPictureElement: {{ id: "video" }},
  fonts: {{ check(query) {{ return query === '16px "Tyrus Sans"'; }}, add(font) {{ fontsAdded.push(font.family); }} }},
  querySelectorAll(selector) {{ return selector === ".sensitive" ? secureFields : []; }}
}};
const orientation = {{ type: "portrait-primary", locked: "", unlocks: 0, async lock(value) {{ this.locked = value; }}, unlock() {{ this.unlocks++; }} }};
const screen = {{ orientation }};
const navigator = {{
  wakeLock: {{}}, share() {{ return Promise.resolve(); }},
  geolocation: {{ fail: false, getCurrentPosition(success, error) {{
    if (this.fail) error({{ code: 1, message: "permission denied" }});
    else success({{ coords: {{ latitude: 51.5, longitude: -0.12, accuracy: 8 }} }});
  }} }}
}};
const hmacCalls = [];
const window = {{
  location: {{ hash: "", pathname: "/", protocol: "http:" }},
  crypto: {{ subtle: {{
    async importKey(format, key, algorithm, extractable, usages) {{ hmacCalls.push({{ format, key: Array.from(key), algorithm, extractable, usages }}); return "key"; }},
    async sign(algorithm, key, message) {{ hmacCalls.push({{ algorithm, key, message: Array.from(message) }}); return new Uint8Array([10, 255]).buffer; }}
  }} }},
  performance: {{ memory: {{ usedJSHeapSize: 1024, totalJSHeapSize: 2048, jsHeapSizeLimit: 4096 }} }},
  EyeDropper: function EyeDropper() {{}}
}};
const crypto = {{ randomUUID() {{ return "123e4567-e89b-42d3-a456-426614174000"; }} }};
class FontFace {{ constructor(family, source) {{ this.family = family; this.source = source; }} async load() {{ return this; }} }}
{WEB_RUNTIME_PREAMBLE}
const position = await getCurrentPosition();
window.isSecureContext = false;
const insecurePosition = await getCurrentPosition();
if (insecurePosition.error?.code !== "ERR_WEB_GEOLOCATION_SECURE_CONTEXT") throw new Error("geolocation secure-context failure was not structured");
window.isSecureContext = true;
navigator.geolocation.fail = true;
const positionError = await getCurrentPosition();
const hmac = await cryptoHmacSha256("key", "message");
const uuid = cryptoRandomUUID();
const fontAvailable = isFontAvailable("Tyrus Sans");
const fontLoaded = await createFontLoader("Tyrus Sans", "/fonts/tyrus.woff2");
FontFace.prototype.load = async () => {{ throw new Error("font load failed"); }};
const fontLoadFailed = await createFontLoader("Tyrus Sans", "/fonts/invalid.woff2");
const orientationLocked = await lockScreenOrientation("landscape-primary");
window.isSecureContext = false;
const insecureOrientationLock = await lockScreenOrientation("portrait-primary");
window.isSecureContext = true;
unlockScreenOrientation();
unlockScreenOrientationLock();
secureErase(".sensitive");
console.log(JSON.stringify({{
  position, positionError, hmac, uuid, hmacCalls: hmacCalls.length, fontAvailable, fontLoaded, fontLoadFailed, fontsAdded,
  pictureInPictureSupported: isPictureInPictureSupported(), pictureInPictureActive: isPictureInPictureActive(),
  wakeLockSupported: isScreenWakeLockSupported(), webShareSupported: isWebShareSupported(),
  eyeDropperAvailable: isEyeDropperAvailable(), orientation: getScreenOrientation(), orientationLocked, insecureOrientationLock,
  requestedOrientation: orientation.locked, orientationUnlocks: orientation.unlocks,
  memoryUsage: JSON.parse(getMemoryUsageInfo()), erasedValue: secureFields[0].value,
  erasedText: secureFields.map((field) => field.textContent)
}}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(actual["position"]["tag"], 0);
    assert_eq!(actual["position"]["value"]["latitude"], 51.5);
    assert_eq!(actual["position"]["value"]["longitude"], -0.12);
    assert_eq!(actual["position"]["value"]["accuracy"], 8);
    assert_eq!(actual["positionError"]["tag"], 1);
    assert_eq!(
        actual["positionError"]["error"]["code"],
        "ERR_WEB_GEOLOCATION_PERMISSION_DENIED"
    );
    assert_eq!(actual["hmac"]["tag"], 0);
    assert_eq!(actual["hmac"]["value"], "0aff");
    assert_eq!(actual["uuid"], "123e4567-e89b-42d3-a456-426614174000");
    assert_eq!(actual["hmacCalls"], 2);
    assert_eq!(actual["fontAvailable"], true);
    assert_eq!(actual["fontLoaded"]["tag"], 0);
    assert_eq!(actual["fontLoaded"]["value"], true);
    assert_eq!(
        actual["fontLoadFailed"]["error"]["code"],
        "ERR_WEB_FONT_LOAD_FAILED"
    );
    assert_eq!(actual["fontsAdded"], serde_json::json!(["Tyrus Sans"]));
    assert_eq!(actual["pictureInPictureSupported"], true);
    assert_eq!(actual["pictureInPictureActive"], true);
    assert_eq!(actual["wakeLockSupported"], true);
    assert_eq!(actual["webShareSupported"], true);
    assert_eq!(actual["eyeDropperAvailable"], true);
    assert_eq!(actual["orientation"], "portrait-primary");
    assert_eq!(actual["orientationLocked"]["tag"], 0);
    assert_eq!(actual["orientationLocked"]["value"], true);
    assert_eq!(
        actual["insecureOrientationLock"]["error"]["code"],
        "ERR_WEB_ORIENTATION_SECURE_CONTEXT"
    );
    assert_eq!(actual["requestedOrientation"], "landscape-primary");
    assert_eq!(actual["orientationUnlocks"], 2);
    assert_eq!(actual["memoryUsage"]["usedJSHeapSize"], 1024);
    assert_eq!(actual["erasedValue"], "");
    assert_eq!(actual["erasedText"], serde_json::json!(["", ""]));
}

#[test]
fn visual_interaction_helpers_apply_expected_geometry_and_release_handlers() {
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
        r##"const listeners = new Map();
const add = (target, event, callback) => {{
  const key = `${{target}}:${{event}}`;
  if (!listeners.has(key)) listeners.set(key, new Set());
  listeners.get(key).add(callback);
}};
const remove = (target, event, callback) => listeners.get(`${{target}}:${{event}}`)?.delete(callback);
const dispatch = (target, event, value = {{}}) => {{
  for (const callback of Array.from(listeners.get(`${{target}}:${{event}}`) || [])) callback(value);
}};
const timers = new Map();
let nextTimer = 1;
const window = {{
  innerWidth: 1024, scrollX: 0, scrollY: 0,
  location: {{ hash: "", pathname: "/", protocol: "http:" }},
  addEventListener(event, callback) {{ add("window", event, callback); }},
  removeEventListener(event, callback) {{ remove("window", event, callback); }},
  setTimeout(callback, delay) {{ const id = nextTimer++; timers.set(id, {{ callback, delay }}); return id; }},
  clearTimeout(id) {{ timers.delete(id); }}
}};
const classes = new Set();
const rippleNodes = [];
const rect = {{ top: 100, bottom: 120, left: 50, right: 150, width: 100, height: 20 }};
const target = {{
  style: {{}}, innerHTML: "<p>a.b axb</p>", clientWidth: 100, clientHeight: 50,
  classList: {{ add(name) {{ classes.add(name); }}, remove(name) {{ classes.delete(name); }} }},
  addEventListener(event, callback) {{ add("target", event, callback); }},
  removeEventListener(event, callback) {{ remove("target", event, callback); }},
  getBoundingClientRect() {{ return rect; }},
  querySelector(selector) {{ return selector === ".tyrus-ripple-effect" ? null : null; }},
  appendChild(node) {{ rippleNodes.push(node); }},
  setPointerCapture() {{}}, releasePointerCapture() {{}}
}};
const floating = {{ style: {{}}, getBoundingClientRect() {{ return {{ width: 80, height: 40 }}; }} }};
const makeRipple = () => ({{ style: {{}}, classList: {{ add(name) {{ this.name = name; }} }}, remove() {{ this.removed = true; }} }});
const document = {{
  querySelector(selector) {{ return selector === "#target" ? target : selector === "#float" ? floating : selector === "#container" ? target : null; }},
  createElement() {{ return makeRipple(); }}
}};
{WEB_RUNTIME_PREAMBLE}
createCssClassToggle("#target", "active", true);
const restoreHighlight = createHighlightSearch("#target", "a.b", "hit");
const highlighted = target.innerHTML;
createFloating("#target", "#float", "bottom");
const floatingPosition = [floating.style.top, floating.style.left];
const dragDeltas = [];
const disposeDrag = createDraggable("#target", (x, y) => dragDeltas.push([x, y]));
dispatch("target", "pointerdown", {{ clientX: 10, clientY: 20, pointerId: 1 }});
dispatch("window", "pointermove", {{ clientX: 18, clientY: 24 }});
dispatch("window", "pointerup", {{ pointerId: 1 }});
dispatch("window", "pointermove", {{ clientX: 30, clientY: 30 }});
const zoomFactors = [];
const disposeWheel = createWheelZoom("#target", (factor) => zoomFactors.push(factor));
let wheelPrevented = 0;
dispatch("target", "wheel", {{ ctrlKey: true, deltaY: -1, preventDefault() {{ wheelPrevented++; }} }});
dispatch("target", "wheel", {{ ctrlKey: false, deltaY: -1, preventDefault() {{ wheelPrevented++; }} }});
const scales = [];
const disposePinch = createPinchZoom("#target", (scale) => scales.push(scale));
const touches = (distance) => [{{ clientX: 0, clientY: 0 }}, {{ clientX: distance, clientY: 0 }}];
dispatch("target", "touchstart", {{ touches: touches(10) }});
dispatch("target", "touchmove", {{ touches: touches(20) }});
dispatch("target", "touchend", {{ touches: [{{}}] }});
dispatch("target", "touchmove", {{ touches: touches(30) }});
const zoomContainer = {{ style: {{}}, addEventListener(event, callback) {{ add("container", event, callback); }}, removeEventListener(event, callback) {{ remove("container", event, callback); }} }};
document.querySelector = (selector) => selector === "#container" ? zoomContainer : selector === "#target" ? target : selector === "#float" ? floating : null;
const disposePanZoom = createPanZoom("#container", "{{}}");
dispatch("container", "pointerdown", {{ button: 0, clientX: 0, clientY: 0 }});
dispatch("window", "pointermove", {{ clientX: 5, clientY: 8 }});
let panWheelPrevented = 0;
dispatch("container", "wheel", {{ deltaY: -1, preventDefault() {{ panWheelPrevented++; }} }});
const panTransform = zoomContainer.style.transform;
const ripple1 = createRipple("#target", "red");
const ripple2 = createClickRipple("#target");
dispatch("target", "pointerdown", {{ clientX: 75, clientY: 110 }});
const rippleCount = rippleNodes.length;
const clickRippleClass = rippleNodes[1].classList.name;
disposeDrag();
disposeWheel();
disposePinch();
disposePanZoom();
ripple1();
ripple2();
restoreHighlight();
createCssClassToggle("#target", "active", false);
dispatch("target", "pointerdown", {{ clientX: 1, clientY: 1 }});
console.log(JSON.stringify({{
  highlighted, floatingPosition, dragDeltas, zoomFactors, wheelPrevented, scales,
  panTransform, panWheelPrevented, rippleCount, clickRippleClass, remainingClasses: Array.from(classes),
  restoredHandlers: Array.from(listeners.values()).every((callbacks) => callbacks.size === 0),
  restoredInnerHtml: target.innerHTML
}}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(
        actual["highlighted"],
        "<p><mark class=\"hit\">a.b</mark> axb</p>"
    );
    assert_eq!(
        actual["floatingPosition"],
        serde_json::json!(["128px", "60px"])
    );
    assert_eq!(actual["dragDeltas"], serde_json::json!([[8, 4]]));
    assert_eq!(actual["zoomFactors"], serde_json::json!([1.05]));
    assert_eq!(actual["wheelPrevented"], 1);
    assert_eq!(actual["scales"], serde_json::json!([2]));
    assert_eq!(actual["panTransform"], "translate(5px, 8px) scale(1.1)");
    assert_eq!(actual["panWheelPrevented"], 1);
    assert_eq!(actual["rippleCount"], 2);
    assert_eq!(actual["clickRippleClass"], "tyrus-ripple-effect");
    assert_eq!(actual["remainingClasses"], serde_json::json!([]));
    assert_eq!(actual["restoredHandlers"], true);
    assert_eq!(actual["restoredInnerHtml"], "<p>a.b axb</p>");
}

#[test]
fn observer_media_history_url_scroll_and_motion_helpers_deliver_events() {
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
        r##"const listeners = new Map();
const add = (target, event, callback) => {{
  const key = `${{target}}:${{event}}`;
  if (!listeners.has(key)) listeners.set(key, new Set());
  listeners.get(key).add(callback);
}};
const remove = (target, event, callback) => listeners.get(`${{target}}:${{event}}`)?.delete(callback);
const dispatch = (target, event, value = {{}}) => {{
  for (const callback of Array.from(listeners.get(`${{target}}:${{event}}`) || [])) callback(value);
}};
const intersectionObservers = [];
const resizeObservers = [];
const mutationObservers = [];
class IntersectionObserver {{ constructor(callback, options) {{ this.callback = callback; this.options = options; this.disconnected = false; intersectionObservers.push(this); }} observe(target) {{ (this.targets ||= []).push(target); }} disconnect() {{ this.disconnected = true; }} }}
class ResizeObserver {{ constructor(callback) {{ this.callback = callback; this.disconnected = false; resizeObservers.push(this); }} observe(target) {{ this.target = target; }} disconnect() {{ this.disconnected = true; }} }}
class MutationObserver {{ constructor(callback) {{ this.callback = callback; this.disconnected = false; mutationObservers.push(this); }} observe(target, options) {{ this.target = target; this.options = options; }} disconnect() {{ this.disconnected = true; }} }}
const scrollListeners = new Set();
const scrollTarget = {{
  scrollTop: 25, scrollHeight: 100, clientHeight: 50,
  addEventListener(event, callback) {{ if (event === "scroll") scrollListeners.add(callback); }},
  removeEventListener(event, callback) {{ if (event === "scroll") scrollListeners.delete(callback); }}
}};
const mediaListeners = new Set();
const media = {{ matches: false, addEventListener(event, callback) {{ if (event === "change") mediaListeners.add(callback); }}, removeEventListener(event, callback) {{ if (event === "change") mediaListeners.delete(callback); }} }};
const window = {{
  location: {{ hash: "", pathname: "/", protocol: "http:" }},
  addEventListener(event, callback) {{ add("window", event, callback); }},
  removeEventListener(event, callback) {{ remove("window", event, callback); }},
  matchMedia(query) {{ this.mediaQuery = query; return media; }}
}};
const element = {{ id: "target" }};
const headings = [{{ id: "intro" }}, {{ id: "details" }}];
const document = {{
  querySelector(selector) {{ return selector === "#target" || selector === "#scroll" ? scrollTarget : null; }},
  querySelectorAll(selector) {{ return selector === ".heading" ? headings : []; }}
}};
const history = {{ state: {{ existing: 1 }}, replaceState(state, title) {{ this.state = state; this.title = title; }} }};
const navigator = {{}};
{WEB_RUNTIME_PREAMBLE}
const sizes = [];
const visibility = [];
const ratios = [];
const activeHeadings = [];
const mutations = [];
const mediaStates = [];
const progress = [];
const motion = [];
const disposeSize = observeElementSize("#target", (width, height) => sizes.push([width, height]));
const disposeVisibility = observeElementVisibility("#target", (value) => visibility.push(value));
const disposeRatio = createIntersectionObserverRatio("#target", (value) => ratios.push(value));
const disposeSpy = createScrollSpy(".heading", (id) => activeHeadings.push(id));
const disposeMutation = createDomMutationWatcher("#target", (count) => mutations.push(count));
const disposeMedia = createMediaQueryList("(min-width: 600px)", (value) => mediaStates.push(value));
const disposeProgress = createScrollProgress((value) => progress.push(value), "#scroll");
const disposeMotion = deviceMotion((x, y, z) => motion.push([x, y, z]));
const queryParams = createUrlSearchParams("?tag=one&tag=two");
const initialParam = queryParams("get", "tag");
const hasParam = queryParams("has", "tag");
const updatedParams = queryParams("set", "page", "2");
const deletedParams = queryParams("delete", "tag");
createHistoryState("tab", "details");
resizeObservers[0].callback([{{ contentRect: {{ width: 80, height: 40 }} }}]);
intersectionObservers[0].callback([{{ isIntersecting: true }}]);
intersectionObservers[1].callback([{{ intersectionRatio: 0.75 }}]);
intersectionObservers[2].callback([{{ isIntersecting: true, target: headings[0] }}, {{ isIntersecting: false, target: headings[1] }}]);
mutationObservers[0].callback([{{ addedNodes: [1, 2], removedNodes: [3] }}]);
media.matches = true;
for (const callback of Array.from(mediaListeners)) callback({{ matches: media.matches }});
for (const callback of Array.from(scrollListeners)) callback();
dispatch("window", "devicemotion", {{ accelerationIncludingGravity: {{ x: 1, y: 2, z: 3 }} }});
disposeSize(); disposeVisibility(); disposeRatio(); disposeSpy(); disposeMutation(); disposeMedia(); disposeProgress(); disposeMotion();
dispatch("window", "devicemotion", {{ accelerationIncludingGravity: {{ x: 9, y: 9, z: 9 }} }});
console.log(JSON.stringify({{
  sizes, visibility, ratios, activeHeadings, mutations, mediaStates, progress, motion,
  mediaQuery: window.mediaQuery, mediaListenersReleased: mediaListeners.size === 0,
  scrollListenersReleased: scrollListeners.size === 0,
  allObserversDisconnected: [...intersectionObservers, ...resizeObservers, ...mutationObservers].every((observer) => observer.disconnected),
  initialParam, hasParam, updatedParams, deletedParams, historyState: history.state,
  motionListenersReleased: (listeners.get("window:devicemotion") || new Set()).size === 0
}}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(actual["sizes"], serde_json::json!([[80, 40]]));
    assert_eq!(actual["visibility"], serde_json::json!([true]));
    assert_eq!(actual["ratios"], serde_json::json!([0.75]));
    assert_eq!(actual["activeHeadings"], serde_json::json!(["intro"]));
    assert_eq!(actual["mutations"], serde_json::json!([3]));
    assert_eq!(actual["mediaStates"], serde_json::json!([false, true]));
    assert_eq!(actual["progress"], serde_json::json!([50]));
    assert_eq!(actual["motion"], serde_json::json!([[1, 2, 3]]));
    assert_eq!(actual["mediaQuery"], "(min-width: 600px)");
    assert_eq!(actual["mediaListenersReleased"], true);
    assert_eq!(actual["scrollListenersReleased"], true);
    assert_eq!(actual["allObserversDisconnected"], true);
    assert_eq!(actual["initialParam"], "one");
    assert_eq!(actual["hasParam"], "true");
    assert_eq!(actual["updatedParams"], "tag=one&tag=two&page=2");
    assert_eq!(actual["deletedParams"], "page=2");
    assert_eq!(actual["historyState"]["existing"], 1);
    assert_eq!(actual["historyState"]["tab"], "details");
    assert_eq!(actual["motionListenersReleased"], true);
}

#[test]
fn file_drop_download_and_form_serialization_preserve_browser_data() {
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
        r##"const listeners = new Map();
const add = (event, callback) => {{
  if (!listeners.has(event)) listeners.set(event, new Set());
  listeners.get(event).add(callback);
}};
const remove = (event, callback) => listeners.get(event)?.delete(callback);
const dispatch = (event, value) => {{ for (const callback of Array.from(listeners.get(event) || [])) callback(value); }};
const fileZone = {{ addEventListener: add, removeEventListener: remove }};
const form = {{}};
class HTMLFormElement {{}}
Object.setPrototypeOf(form, HTMLFormElement.prototype);
class FormData {{ constructor() {{ this.values = [["tag", "first"], ["tag", "second"], ["count", 3]]; }} forEach(callback) {{ for (const [key, value] of this.values) callback(value, key); }} }}
const anchor = {{ href: "", download: "", click() {{ this.clicked = true; }} }};
const body = {{
  appendChild(node) {{ this.child = node; }},
  removeChild(node) {{ if (this.child === node) this.child = null; }}
}};
const document = {{
  body,
  querySelector(selector) {{ return selector === "#files" ? fileZone : selector === "#form" ? form : null; }},
  createElement(tag) {{ return tag === "a" ? anchor : {{}}; }}
}};
class FileReader {{ readAsText(file) {{ this.onload({{ target: {{ result: `contents:${{file.name}}` }} }}); }} }}
const URL = {{ createObjectURL(blob) {{ return `blob:download:${{blob.size}}:${{blob.type}}`; }}, revokeObjectURL(url) {{ this.revoked = url; }} }};
const window = {{ location: {{ hash: "", pathname: "/", protocol: "http:" }} }};
{WEB_RUNTIME_PREAMBLE}
const readFiles = [];
const droppedFiles = [];
const disposeReader = createFileDropReader("#files", (name, contents) => readFiles.push([name, contents]));
const disposeZone = createFileDropZone("#files", (filesJson) => droppedFiles.push(JSON.parse(filesJson)));
let dragPrevented = 0;
const dragOver = {{ preventDefault() {{ dragPrevented++; }}, dataTransfer: {{}} }};
dispatch("dragover", dragOver);
let dropPrevented = 0;
const drop = {{
  preventDefault() {{ dropPrevented++; }},
  dataTransfer: {{ files: [{{ name: "report.csv", size: 12, type: "text/csv" }}] }}
}};
dispatch("drop", drop);
const serialized = serializeForm("#form");
downloadFile("greeting.txt", "hello", "text/plain");
disposeReader();
disposeZone();
dispatch("drop", drop);
console.log(JSON.stringify({{
  readFiles, droppedFiles, dragPrevented, dropPrevented, dropEffect: dragOver.dataTransfer.dropEffect,
  serialized, downloadClicked: anchor.clicked, filename: anchor.download, downloadUrl: anchor.href,
  revokedUrl: URL.revoked, bodyEmpty: body.child === null,
  listenersReleased: Array.from(listeners.values()).every((callbacks) => callbacks.size === 0)
}}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(
        actual["readFiles"],
        serde_json::json!([["report.csv", "contents:report.csv"]])
    );
    assert_eq!(
        actual["droppedFiles"],
        serde_json::json!([[{"name": "report.csv", "size": 12, "type": "text/csv"}]])
    );
    assert_eq!(actual["dragPrevented"], 2);
    assert_eq!(actual["dropPrevented"], 2);
    assert_eq!(actual["dropEffect"], "copy");
    assert_eq!(actual["serialized"], "tag=first&tag=second&count=3");
    assert_eq!(actual["downloadClicked"], true);
    assert_eq!(actual["filename"], "greeting.txt");
    assert_eq!(actual["downloadUrl"], "blob:download:5:text/plain");
    assert_eq!(actual["revokedUrl"], "blob:download:5:text/plain");
    assert_eq!(actual["bodyEmpty"], true);
    assert_eq!(actual["listenersReleased"], true);
}

#[test]
fn timer_gesture_focus_leave_and_telemetry_helpers_release_resources() {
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
        r##"const targetListeners = new Map();
const windowListeners = new Map();
const documentListeners = new Map();
const makeTarget = (listeners) => ({{
  addEventListener(event, callback) {{ if (!listeners.has(event)) listeners.set(event, new Set()); listeners.get(event).add(callback); }},
  removeEventListener(event, callback) {{ listeners.get(event)?.delete(callback); }}
}});
const target = makeTarget(targetListeners);
const windowTarget = makeTarget(windowListeners);
const documentTarget = makeTarget(documentListeners);
const fire = (listeners, event, value) => {{ for (const callback of Array.from(listeners.get(event) || [])) callback(value); }};
let nextTimer = 1;
const timers = new Map();
const browserSetTimeout = (callback, delay) => {{ const id = nextTimer++; timers.set(id, {{ callback, delay }}); return id; }};
const browserClearTimeout = (id) => timers.delete(id);
const runTimer = (id) => {{ const timer = timers.get(id); if (timer) {{ timers.delete(id); timer.callback(); }} }};
const frameCalls = [];
let activeElement;
const first = {{ focus() {{ activeElement = this; }} }};
const last = {{ focus() {{ activeElement = this; }} }};
const container = {{
  addEventListener: documentTarget.addEventListener, removeEventListener: documentTarget.removeEventListener,
  querySelectorAll() {{ return [first, last]; }}, contains(node) {{ return node === first || node === last; }}
}};
const document = {{ ...documentTarget, activeElement, querySelector(selector) {{ return selector === "#target" ? target : selector === "#trap" ? container : null; }} }};
const browserRequestAnimationFrame = (callback) => {{ frameCalls.push(callback); return frameCalls.length; }};
const browserCancelAnimationFrame = (id) => {{ frameCalls[id - 1] = null; }};
const window = {{ ...windowTarget, location: {{ hash: "", pathname: "/", protocol: "http:" }}, setTimeout: browserSetTimeout, clearTimeout: browserClearTimeout, requestAnimationFrame: browserRequestAnimationFrame, cancelAnimationFrame: browserCancelAnimationFrame }};
const performance = {{ now: () => 12.5 }};
{WEB_RUNTIME_PREAMBLE}
const debounceValues = [];
const debounce = createDebounceDispatcher(10, (value) => debounceValues.push(value));
debounce("first");
const oldDebounceTimer = Array.from(timers.keys()).at(-1);
debounce("last");
const debounceTimer = Array.from(timers.keys()).at(-1);
runTimer(oldDebounceTimer);
runTimer(debounceTimer);
const throttleValues = [];
const throttle = createThrottleDispatcher(100, (value) => throttleValues.push(value));
const originalNow = Date.now;
let now = 1000;
Date.now = () => now;
throttle("immediate");
throttle("queued");
const throttleTimer = Array.from(timers.keys()).at(-1);
now = 1100;
runTimer(throttleTimer);
Date.now = originalNow;
const idleEvents = [];
const disposeIdle = createIdleTimer(25, () => idleEvents.push("idle"), () => idleEvents.push("active"));
const idleTimer = Array.from(timers.keys()).at(-1);
runTimer(idleTimer);
fire(windowListeners, "mousemove", {{}});
const activeTimer = Array.from(timers.keys()).at(-1);
runTimer(activeTimer);
const longPressEvents = [];
const disposeLongPress = createLongPress("#target", 30, () => longPressEvents.push("long"));
fire(targetListeners, "pointerdown", {{}});
runTimer(Array.from(timers.keys()).at(-1));
fire(targetListeners, "pointerdown", {{}});
fire(targetListeners, "pointerup", {{}});
const swipeEvents = [];
const disposeSwipe = createSwipe("#target", 20, (direction) => swipeEvents.push(direction));
fire(targetListeners, "touchstart", {{ changedTouches: [{{ screenX: 10, screenY: 10 }}] }});
fire(targetListeners, "touchend", {{ changedTouches: [{{ screenX: 45, screenY: 12 }}] }});
const leaveEvents = [];
const disposeLeave = createPageLeave(() => leaveEvents.push("leave"));
fire(documentListeners, "mouseleave", {{ clientY: 0 }});
fire(documentListeners, "mouseleave", {{ clientY: 20 }});
const samples = [];
const disposeTelemetry = createInteractionTelemetry("button", (sample) => samples.push(JSON.parse(sample)));
fire(windowListeners, "pointerup", {{ clientX: 4, clientY: 8, type: "pointerup" }});
const disposeTrap = createFocusTrap("#trap");
activeElement = last;
let prevented = 0;
fire(documentListeners, "keydown", {{ key: "Tab", shiftKey: false, preventDefault() {{ prevented++; }} }});
disposeIdle(); disposeLongPress(); disposeSwipe(); disposeLeave(); disposeTelemetry(); disposeTrap();
console.log(JSON.stringify({{
  debounceValues, throttleValues, idleEvents, longPressEvents, swipeEvents, leaveEvents, samples,
  focusWrapped: activeElement === first, prevented,
  listenersReleased: Array.from([...targetListeners.values(), ...windowListeners.values(), ...documentListeners.values()]).every((set) => set.size === 0),
  timersReleased: timers.size === 0
}}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(actual["debounceValues"], serde_json::json!(["last"]));
    assert_eq!(
        actual["throttleValues"],
        serde_json::json!(["immediate", "queued"])
    );
    assert_eq!(
        actual["idleEvents"],
        serde_json::json!(["idle", "active", "idle"])
    );
    assert_eq!(actual["longPressEvents"], serde_json::json!(["long"]));
    assert_eq!(actual["swipeEvents"], serde_json::json!(["right"]));
    assert_eq!(actual["leaveEvents"], serde_json::json!(["leave"]));
    assert_eq!(actual["samples"][0]["component"], "button");
    assert_eq!(actual["samples"][0]["x"], 4);
    assert_eq!(actual["focusWrapped"], true);
    assert_eq!(actual["prevented"], 1);
    assert_eq!(actual["listenersReleased"], true);
    assert_eq!(actual["timersReleased"], true);
}

#[test]
fn frame_idle_network_scroll_and_hover_controllers_follow_lifecycle() {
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
        r##"const listeners = new Map();
const makeTarget = () => ({{
  addEventListener(event, callback) {{ if (!listeners.has(event)) listeners.set(event, new Set()); listeners.get(event).add(callback); }},
  removeEventListener(event, callback) {{ listeners.get(event)?.delete(callback); }}
}});
const target = makeTarget();
const fire = (event, value) => {{ for (const callback of Array.from(listeners.get(event) || [])) callback(value); }};
let nextTimer = 1;
const timers = new Map();
const frames = new Map();
const setBrowserTimeout = (callback) => {{ const id = nextTimer++; timers.set(id, callback); return id; }};
const clearBrowserTimeout = (id) => timers.delete(id);
const requestFrame = (callback) => {{ const id = nextTimer++; frames.set(id, callback); return id; }};
const cancelFrame = (id) => frames.delete(id);
const runTimer = (id) => {{ const callback = timers.get(id); if (callback) {{ timers.delete(id); callback(); }} }};
const runFrame = (id, time) => {{ const callback = frames.get(id); if (callback) {{ frames.delete(id); callback(time); }} }};
const targetElement = {{ ...target, scrollHeight: 500, scrollTop: 450, clientHeight: 100 }};
const card = {{ ...makeTarget(), style: {{ display: "none" }} }};
const document = {{ ...makeTarget(), querySelector(selector) {{ return selector === "#scroll" ? targetElement : selector === "#hover" ? target : selector === "#card" ? card : null; }}, documentElement: {{ scrollHeight: 500 }} }};
const connection = {{ downlink: 8.5, ...makeTarget() }};
const navigator = {{ connection }};
let now = 10;
const performance = {{ now: () => now }};
const window = {{ ...makeTarget(), location: {{ hash: "", pathname: "/", protocol: "http:" }}, setTimeout: setBrowserTimeout, clearTimeout: clearBrowserTimeout, requestAnimationFrame: requestFrame, cancelAnimationFrame: cancelFrame }};
{WEB_RUNTIME_PREAMBLE}
const fpsValues = [];
const disposeFps = createFps((fps) => fpsValues.push(fps));
const firstFrame = Array.from(frames.keys()).at(-1);
runFrame(firstFrame, 1010);
const nextFrame = Array.from(frames.keys()).at(-1);
runFrame(nextFrame, 1020);
const idleValues = [];
const disposeIdleCallback = createIdleCallback((remaining) => idleValues.push(remaining), 20);
const idleTimer = Array.from(timers.keys()).at(-1);
runTimer(idleTimer);
const bandwidth = [];
const disposeBandwidth = createNetworkBandwidthSampler((value) => bandwidth.push(value));
connection.downlink = 3.25;
fire("change");
let resolveLoad;
const loadMore = () => new Promise((resolve) => {{ resolveLoad = resolve; }});
const loadCalls = [];
const disposeInfinite = createInfiniteScroll("#scroll", () => {{ loadCalls.push("load"); return loadMore(); }}, 75);
for (const callback of Array.from(listeners.get("scroll") || [])) callback();
for (const callback of Array.from(listeners.get("scroll") || [])) callback();
resolveLoad("loaded");
await Promise.resolve();
const hoverDispose = createHoverCard("#hover", "#card", 5);
fire("mouseenter");
const showTimer = Array.from(timers.keys()).at(-1);
runTimer(showTimer);
const visibleAfterEnter = card.style.display;
fire("mouseleave");
const hideTimer = Array.from(timers.keys()).at(-1);
runTimer(hideTimer);
const hiddenAfterLeave = card.style.display;
disposeFps(); disposeIdleCallback(); disposeBandwidth(); disposeInfinite(); hoverDispose();
console.log(JSON.stringify({{
  fpsValues, idleValues, bandwidth, loadCalls, visibleAfterEnter, hiddenAfterLeave,
  listenersReleased: Array.from(listeners.values()).every((set) => set.size === 0),
  framesReleased: frames.size === 0, timersReleased: timers.size === 0
}}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(actual["fpsValues"], serde_json::json!([1]));
    assert_eq!(actual["idleValues"], serde_json::json!([16]));
    assert_eq!(actual["bandwidth"], serde_json::json!([8.5, 3.25]));
    assert_eq!(actual["loadCalls"], serde_json::json!(["load"]));
    assert_eq!(actual["visibleAfterEnter"], "block");
    assert_eq!(actual["hiddenAfterLeave"], "none");
    assert_eq!(actual["listenersReleased"], true);
    assert_eq!(actual["framesReleased"], true);
    assert_eq!(actual["timersReleased"], true);
}

#[test]
fn spring_tween_virtual_scroll_tilt_and_pointer_lock_have_stable_contracts() {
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
        r##"const targetListeners = new Map();
const documentListeners = new Map();
const add = (map, event, callback) => {{ if (!map.has(event)) map.set(event, new Set()); map.get(event).add(callback); }};
const remove = (map, event, callback) => map.get(event)?.delete(callback);
const target = {{ addEventListener(event, callback) {{ add(targetListeners, event, callback); }}, removeEventListener(event, callback) {{ remove(targetListeners, event, callback); }}, style: {{}}, scrollTop: 0, clientHeight: 100, getBoundingClientRect() {{ return {{ left: 0, top: 0, width: 100, height: 50 }}; }}, requestPointerLock() {{ this.requested = true; }} }};
const document = {{ pointerLockElement: target, addEventListener(event, callback) {{ add(documentListeners, event, callback); }}, removeEventListener(event, callback) {{ remove(documentListeners, event, callback); }}, exitPointerLock() {{ this.pointerLockElement = null; this.exited = true; }}, querySelector(selector) {{ return selector === "#target" ? target : null; }} }};
let nextId = 1;
const frames = new Map();
const requestFrame = (callback) => {{ const id = nextId++; frames.set(id, callback); return id; }};
const cancelFrame = (id) => frames.delete(id);
const runFrame = (id, time) => {{ const callback = frames.get(id); if (callback) {{ frames.delete(id); callback(time); }} }};
const window = {{ location: {{ hash: "", pathname: "/", protocol: "http:" }}, requestAnimationFrame: requestFrame, cancelAnimationFrame: cancelFrame }};
const EyeDropperFixture = window.EyeDropper;
const performance = {{ now: () => 0 }};
{WEB_RUNTIME_PREAMBLE}
let springValue;
let setSpring;
const disposeSpring = createRoot((dispose) => {{ [springValue, setSpring] = createSpring(0, 100, 10); return dispose; }});
setSpring(10);
let springFrame = Array.from(frames.keys()).at(-1);
runFrame(springFrame, 16);
springFrame = Array.from(frames.keys()).at(-1);
runFrame(springFrame, 32);
const springFirstStep = springValue();
let tweenValue;
let setTween;
const disposeTween = createRoot((dispose) => {{ [tweenValue, setTween] = createTween(0, 100, "linear"); return dispose; }});
setTween(20);
let tweenFrame = Array.from(frames.keys()).at(-1);
runFrame(tweenFrame, 100);
tweenFrame = Array.from(frames.keys()).at(-1);
runFrame(tweenFrame, 200);
const tweenFinal = tweenValue();
const ranges = [];
const disposeVirtual = createVirtualList("#target", 100, 20, (start, end) => ranges.push([start, end]));
target.scrollTop = 200;
target.clientHeight = 100;
for (const callback of Array.from(targetListeners.get("scroll") || [])) callback();
const virtualWindow = JSON.parse(createVirtualScrollWindow(100, 20, 100, 200));
const disposeTilt = createTilt("#target", 10);
for (const callback of Array.from(targetListeners.get("mousemove") || [])) callback({{ clientX: 100, clientY: 25 }});
const tilted = target.style.transform;
for (const callback of Array.from(targetListeners.get("mouseleave") || [])) callback();
const resetTilt = target.style.transform;
const pointerMoves = [];
const disposePointer = createPointerLock("#target", (x, y) => pointerMoves.push([x, y]));
for (const callback of Array.from(targetListeners.get("click") || [])) callback();
for (const callback of Array.from(documentListeners.get("mousemove") || [])) callback({{ movementX: 3, movementY: -2 }});
disposeVirtual(); disposeTilt(); disposePointer(); disposeSpring(); disposeTween();
console.log(JSON.stringify({{
  springFirstStep, tweenFinal, ranges, virtualWindow, tilted, resetTilt, pointerMoves,
  pointerLockRequested: target.requested, pointerLockReleased: document.exited,
  listenersReleased: [...targetListeners.values(), ...documentListeners.values()].every((set) => set.size === 0),
  animationFramesReleased: frames.size === 0
}}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert!(actual["springFirstStep"].as_f64().unwrap_or_default() > 0.0);
    assert_eq!(actual["tweenFinal"], 20.0);
    assert_eq!(actual["ranges"], serde_json::json!([[0, 9], [8, 17]]));
    assert_eq!(actual["virtualWindow"]["startIndex"], 10);
    assert_eq!(actual["virtualWindow"]["endIndex"], 17);
    assert_eq!(actual["virtualWindow"]["offsetY"], 200);
    assert_eq!(actual["virtualWindow"]["totalHeight"], 2000);
    assert!(
        actual["tilted"]
            .as_str()
            .unwrap_or_default()
            .contains("rotateY(10.00deg)")
    );
    assert!(
        actual["resetTilt"]
            .as_str()
            .unwrap_or_default()
            .contains("rotateX(0deg)")
    );
    assert_eq!(actual["pointerMoves"], serde_json::json!([[3, -2]]));
    assert_eq!(actual["pointerLockRequested"], true);
    assert_eq!(actual["pointerLockReleased"], true);
    assert_eq!(actual["listenersReleased"], true);
    assert_eq!(actual["animationFramesReleased"], true);
}

#[test]
fn permission_and_recognition_apis_handle_success_denial_and_late_results() {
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
        r##"const frames = new Map();
let nextFrame = 1;
const requestFrame = (callback) => {{ const id = nextFrame++; frames.set(id, callback); return id; }};
const cancelFrame = (id) => frames.delete(id);
const notificationEvents = [];
class Notification {{ static permission = "default"; static async requestPermission() {{ notificationEvents.push("request"); Notification.permission = "granted"; return "granted"; }} constructor(title, options) {{ notificationEvents.push([title, options.body, options.icon]); }} }}
let eyeDropperMode = "success";
class Recognition {{ constructor() {{ this.commands = []; }} start() {{ this.commands.push("start"); }} stop() {{ this.commands.push("stop"); }} abort() {{ this.commands.push("abort"); }} }}
let recognition;
class SpeechRecognition {{ constructor() {{ recognition = new Recognition(); return recognition; }} }}
let resolveDetection;
class BarcodeDetector {{ detect() {{ return new Promise((resolve) => {{ resolveDetection = resolve; }}); }} }}
const video = {{ readyState: 2 }};
const document = {{ querySelector(selector) {{ return selector === "#video" ? video : null; }}, location: {{ href: "https://example.test" }} }};
const navigator = {{ async share(data) {{ this.shared = data; if (this.rejectShare) throw Object.assign(new Error("cancelled"), {{ name: "AbortError" }}); }} }};
const window = {{ location: {{ hash: "", pathname: "/", protocol: "https:" }}, EyeDropper: class {{ async open() {{ if (eyeDropperMode === "abort") throw Object.assign(new Error("cancelled"), {{ name: "AbortError" }}); return {{ sRGBHex: "#1a2b3c" }}; }} }}, Notification, SpeechRecognition, BarcodeDetector, requestAnimationFrame: requestFrame, cancelAnimationFrame: cancelFrame }};
const EyeDropperFixture = window.EyeDropper;
const performance = {{ now: () => 0 }};
{WEB_RUNTIME_PREAMBLE}
const eyeColor = await createEyeDropperPicker();
eyeDropperMode = "abort";
const cancelledEyeDropper = await createEyeDropperPicker();
eyeDropperMode = "success";
window.isSecureContext = false;
const insecureEyeDropper = await createEyeDropperPicker();
window.isSecureContext = true;
window.EyeDropper = undefined;
const unsupportedEyeDropper = await createEyeDropperPicker();
window.EyeDropper = EyeDropperFixture;
const notificationSent = await createSystemNotification("Build finished", "Ready", "/icon.png");
Notification.permission = "denied";
const deniedSystemNotification = await createSystemNotification("Blocked", "No permission");
Notification.permission = "granted";
const shareSent = await createWebShareTarget("Release", "Version 1", "https://example.test/release");
navigator.rejectShare = true;
const shareCancelled = await createWebShareTarget("Release", "Version 1", "https://example.test/release");
const recognized = [];
let disposeSpeech;
const speechController = createRoot((dispose) => {{ disposeSpeech = dispose; return createSpeechRecognizer("en-US", (text, final) => recognized.push([text, final])); }});
speechController("start"); speechController("stop");
recognition.onresult({{ resultIndex: 0, results: [Object.assign([{{ transcript: "hello" }}], {{ isFinal: true }})] }});
disposeSpeech();
const speechWasDetached = recognition.onresult === null;
const detected = [];
const disposeScanner = createBarcodeScanner("#video", (value) => detected.push(value));
const pendingScan = Array.from(frames.entries()).at(-1);
frames.delete(pendingScan[0]);
pendingScan[1](0);
disposeScanner();
resolveDetection([{{ rawValue: "late-code" }}]);
await Promise.resolve(); await Promise.resolve();
console.log(JSON.stringify({{
  eyeColor, cancelledEyeDropper, insecureEyeDropper, unsupportedEyeDropper, notificationSent, deniedSystemNotification, notificationEvents, shareSent, shareCancelled, shared: navigator.shared,
  recognized, speechWasDetached, speechCommands: recognition.commands, detected,
  barcodeFramesAfterDispose: frames.size, notificationGranted: Notification.permission
}}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(actual["eyeColor"]["tag"], 0);
    assert_eq!(actual["eyeColor"]["value"], "#1a2b3c");
    assert_eq!(
        actual["cancelledEyeDropper"]["error"]["code"],
        "ERR_WEB_EYEDROPPER_ABORTED"
    );
    assert_eq!(
        actual["insecureEyeDropper"]["error"]["code"],
        "ERR_WEB_EYEDROPPER_SECURE_CONTEXT"
    );
    assert_eq!(
        actual["unsupportedEyeDropper"]["error"]["code"],
        "ERR_WEB_EYEDROPPER_UNSUPPORTED"
    );
    assert_eq!(actual["notificationSent"]["tag"], 0);
    assert_eq!(actual["notificationSent"]["value"], true);
    assert_eq!(
        actual["deniedSystemNotification"]["error"]["code"],
        "ERR_WEB_NOTIFICATION_PERMISSION_DENIED"
    );
    assert_eq!(actual["notificationEvents"][0], "request");
    assert_eq!(actual["notificationEvents"][1][0], "Build finished");
    assert_eq!(actual["notificationEvents"][1][1], "Ready");
    assert_eq!(actual["notificationEvents"][1][2], "/icon.png");
    assert_eq!(actual["shareSent"]["tag"], 0);
    assert_eq!(actual["shareSent"]["value"], true);
    assert_eq!(
        actual["shareCancelled"]["error"]["code"],
        "ERR_WEB_SHARE_ABORTED"
    );
    assert_eq!(actual["shared"]["url"], "https://example.test/release");
    assert_eq!(actual["recognized"], serde_json::json!([["hello", true]]));
    assert_eq!(actual["speechWasDetached"], true);
    assert_eq!(
        actual["speechCommands"],
        serde_json::json!(["start", "stop", "abort"])
    );
    assert_eq!(actual["detected"], serde_json::json!([]));
    assert_eq!(actual["barcodeFramesAfterDispose"], 0);
    assert_eq!(actual["notificationGranted"], "granted");
}

#[test]
fn keyframes_sorting_gamepad_and_orientation_follow_browser_contracts() {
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
        r##"const listeners = new Map();
const target = {{
  addEventListener(event, callback) {{ if (!listeners.has(event)) listeners.set(event, new Set()); listeners.get(event).add(callback); }},
  removeEventListener(event, callback) {{ listeners.get(event)?.delete(callback); }}
}};
const first = {{ closest() {{ return this; }} }};
const second = {{ closest() {{ return this; }} }};
const container = {{ ...target, children: [first, second], contains(node) {{ return this.children.includes(node); }} }};
const animationCalls = [];
const animated = {{ animate(keyframes, options) {{ animationCalls.push(["animate", keyframes, options]); return {{ play() {{ animationCalls.push(["play"]); }}, pause() {{ animationCalls.push(["pause"]); }}, reverse() {{ animationCalls.push(["reverse"]); }}, finish() {{ animationCalls.push(["finish"]); }}, cancel() {{ animationCalls.push(["cancel"]); }} }}; }} }};
let orientationFailure = false;
let unlocked = false;
const screen = {{ orientation: {{ async lock(value) {{ if (orientationFailure) throw new Error("denied"); this.value = value; }}, unlock() {{ unlocked = true; }} }} }};
const navigator = {{ getGamepads() {{ return [{{ id: "Test Pad", connected: true, axes: [0.25, -1], buttons: [{{ pressed: true, value: 1 }}, {{ pressed: false, value: 0.4 }}] }}]; }} }};
const document = {{ querySelector(selector) {{ return selector === "#list" ? container : selector === "#animated" ? animated : null; }} }};
const window = {{ location: {{ hash: "", pathname: "/", protocol: "https:" }} }};
{WEB_RUNTIME_PREAMBLE}
let animationController;
const disposeAnimation = createRoot((dispose) => {{ animationController = createKeyframeAnimation("#animated", JSON.stringify([{{ opacity: 0 }}, {{ opacity: 1 }}]), JSON.stringify({{ duration: 250 }})); return dispose; }});
animationController("pause"); animationController("reverse"); animationController("finish");
disposeAnimation();
const reordered = [];
const disposeSortable = createSortableList("#list", (from, to) => reordered.push([from, to]));
const added = listeners.get("dragstart");
for (const callback of Array.from(added || [])) callback({{ target: first, dataTransfer: {{ setData(type, value) {{ this.value = [type, value]; }} }} }});
let prevented = 0;
for (const callback of Array.from(listeners.get("dragover") || [])) callback({{ preventDefault() {{ prevented++; }}, dataTransfer: {{}} }});
for (const callback of Array.from(listeners.get("drop") || [])) callback({{ target: second, preventDefault() {{ prevented++; }}, dataTransfer: {{}} }});
disposeSortable();
const gamepad = JSON.parse(createGamepad(0)());
const orientationLocked = await createScreenOrientationLock("landscape-primary");
orientationFailure = true;
const orientationDenied = await createScreenOrientationLock("portrait");
unlockScreenOrientationLock();
console.log(JSON.stringify({{
  animationCalls, reordered, prevented, sortableListenersReleased: Array.from(listeners.values()).every((set) => set.size === 0),
  gamepad, orientationLocked, orientationDenied, orientation: screen.orientation.value, unlocked
}}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(actual["animationCalls"][0][0], "animate");
    assert_eq!(actual["animationCalls"][0][2]["duration"], 250);
    assert_eq!(actual["animationCalls"][1][0], "pause");
    assert_eq!(actual["animationCalls"][2][0], "reverse");
    assert_eq!(actual["animationCalls"][3][0], "finish");
    assert_eq!(actual["animationCalls"][4][0], "cancel");
    assert_eq!(actual["reordered"], serde_json::json!([[0, 1]]));
    assert_eq!(actual["prevented"], 2);
    assert_eq!(actual["sortableListenersReleased"], true);
    assert_eq!(actual["gamepad"]["id"], "Test Pad");
    assert_eq!(actual["gamepad"]["axes"], serde_json::json!([0.25, -1]));
    assert_eq!(actual["gamepad"]["buttons"][1]["value"], 0.4);
    assert_eq!(actual["orientationLocked"]["tag"], 0);
    assert_eq!(actual["orientationLocked"]["value"], true);
    assert_eq!(actual["orientationDenied"]["tag"], 1);
    assert_eq!(
        actual["orientationDenied"]["error"]["code"],
        "ERR_WEB_ORIENTATION_LOCK_FAILED"
    );
    assert_eq!(actual["orientation"], "landscape-primary");
    assert_eq!(actual["unlocked"], true);
}

#[test]
fn canvas_recorder_stops_captured_tracks_and_returns_recorded_blob_url() {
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
        r##"let trackStops = 0;
const track = {{ stop() {{ trackStops++; }} }};
const stream = {{ getTracks() {{ return [track]; }} }};
const canvas = {{ captureStream(fps) {{ this.fps = fps; return stream; }} }};
globalThis.MediaRecorder = class {{ static isTypeSupported(type) {{ return type === "video/webm"; }} constructor(value, options) {{ this.stream = value; this.options = options; this.state = "inactive"; }} start() {{ this.state = "recording"; this.ondataavailable({{ data: new Blob(["recorded"], {{ type: this.options.mimeType }}) }}); }} stop() {{ this.state = "inactive"; queueMicrotask(() => {{ if (typeof this.onstop === "function") this.onstop(); }}); }} }};
const anchor = {{ click() {{}} }};
const document = {{ querySelector(selector) {{ return selector === "#canvas" ? canvas : null; }} }};
const URL = {{ createObjectURL(blob) {{ return `blob:recording:${{blob.size}}:${{blob.type}}`; }} }};
const window = {{ location: {{ hash: "", pathname: "/", protocol: "https:" }} }};
{WEB_RUNTIME_PREAMBLE}
const control = createCanvasRecorder("#canvas", "video/webm");
const startResult = await control("start");
const duplicateStart = await control("start");
const invalidAction = await control("pause");
const firstStop = control("stop");
const concurrentStop = control("stop");
const restartWhileStopping = await control("start");
const [stopResult, concurrentStopResult] = await Promise.all([firstStop, concurrentStop]);
const secondStop = await control("stop");
const missingControl = createCanvasRecorder("#missing", "video/webm");
const missingResult = await missingControl("start");
const unsupportedMimeControl = createCanvasRecorder("#canvas", "video/unknown");
const unsupportedMimeResult = await unsupportedMimeControl("start");
let disposeRecorderOwner;
const scopedControl = createRoot((dispose, registerCleanup) => {{ disposeRecorderOwner = dispose; return createCanvasRecorder("#canvas", "video/webm"); }});
const scopedStart = await scopedControl("start");
disposeRecorderOwner();
const disposedResult = await scopedControl("stop");
console.log(JSON.stringify({{ startResult, duplicateStart, invalidAction, stopResult, concurrentStopResult, restartWhileStopping, secondStop, missingResult, unsupportedMimeResult, scopedStart, disposedResult, trackStops, fps: canvas.fps }}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(actual["startResult"]["tag"], 0);
    assert_eq!(actual["startResult"]["value"], "recording");
    assert_eq!(
        actual["duplicateStart"]["error"]["code"],
        "ERR_WEB_CANVAS_RECORDER_ALREADY_ACTIVE"
    );
    assert_eq!(
        actual["invalidAction"]["error"]["code"],
        "ERR_WEB_CANVAS_RECORDER_INVALID_ACTION"
    );
    assert_eq!(actual["stopResult"]["tag"], 0);
    assert_eq!(actual["stopResult"]["value"], "blob:recording:8:video/webm");
    assert_eq!(actual["concurrentStopResult"]["tag"], 0);
    assert_eq!(
        actual["concurrentStopResult"]["value"],
        "blob:recording:8:video/webm"
    );
    assert_eq!(
        actual["restartWhileStopping"]["error"]["code"],
        "ERR_WEB_CANVAS_RECORDER_ALREADY_ACTIVE"
    );
    assert_eq!(actual["secondStop"]["value"], "");
    assert_eq!(
        actual["missingResult"]["error"]["code"],
        "ERR_WEB_CANVAS_RECORDER_ELEMENT_NOT_FOUND"
    );
    assert_eq!(
        actual["unsupportedMimeResult"]["error"]["code"],
        "ERR_WEB_CANVAS_RECORDER_MIME_UNSUPPORTED"
    );
    assert_eq!(actual["scopedStart"]["value"], "recording");
    assert_eq!(
        actual["disposedResult"]["error"]["code"],
        "ERR_WEB_CANVAS_RECORDER_DISPOSED"
    );
    assert_eq!(actual["trackStops"], 2);
    assert_eq!(actual["fps"], 30);
}

#[test]
fn viewport_prefetch_focus_worker_and_router_alias_helpers_work() {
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
        r##"const timers = new Map();
let nextTimer = 1;
const browserSetTimeout = (callback) => {{ const id = nextTimer++; timers.set(id, callback); return id; }};
const browserClearTimeout = (id) => timers.delete(id);
const runTimer = (id) => {{ const callback = timers.get(id); if (callback) {{ timers.delete(id); callback(); }} }};
const targetListeners = new Map();
const focusTarget = {{
  addEventListener(event, callback) {{ if (!targetListeners.has(event)) targetListeners.set(event, new Set()); targetListeners.get(event).add(callback); }},
  removeEventListener(event, callback) {{ targetListeners.get(event)?.delete(callback); }},
  querySelectorAll() {{ return [first, last]; }}
}};
let active = null;
const first = {{ focus() {{ active = this; }} }};
const last = {{ focus() {{ active = this; }} }};
const target = {{}};
const observers = [];
class IntersectionObserver {{ constructor(callback) {{ this.callback = callback; this.disconnected = false; observers.push(this); }} observe(element) {{ this.element = element; }} disconnect() {{ this.disconnected = true; }} }}
const links = [];
const document = {{ activeElement: last, head: {{ appendChild(link) {{ links.push(link); }} }}, createElement(tag) {{ return {{ tag }}; }}, querySelector(selector) {{ return selector === "#visible" ? target : selector === "#focus" ? focusTarget : selector === "#hover" ? hoverTarget : null; }} }};
const hoverListeners = new Map();
const hoverTarget = {{ addEventListener(event, callback) {{ if (!hoverListeners.has(event)) hoverListeners.set(event, new Set()); hoverListeners.get(event).add(callback); }}, removeEventListener(event, callback) {{ hoverListeners.get(event)?.delete(callback); }} }};
let worker;
class Worker {{ constructor(url) {{ if (url === "/bad-worker.js") throw new Error("worker creation failed"); this.url = url; worker = this; }} postMessage(data) {{ this.sent = data; }} terminate() {{ this.terminated = true; }} }}
const windowListeners = new Map();
const window = {{ location: {{ hash: "#top", pathname: "/", search: "?q=tyrus", protocol: "https:" }}, setTimeout: browserSetTimeout, clearTimeout: browserClearTimeout, addEventListener(event, callback) {{ if (!windowListeners.has(event)) windowListeners.set(event, new Set()); windowListeners.get(event).add(callback); }}, removeEventListener(event, callback) {{ windowListeners.get(event)?.delete(callback); }} }};
{WEB_RUNTIME_PREAMBLE}
let visible;
let disposeViewport;
createRoot((dispose) => {{ visible = inViewport("#visible"); disposeViewport = dispose; }});
await Promise.resolve();
observers[0].callback([{{ isIntersecting: true }}]);
const visibleResult = visible();
disposeViewport();
const viewportObserverDisconnected = observers[0].disconnected;
const disposeFocus = trapFocusWithin("#focus");
let focusPrevented = 0;
for (const callback of Array.from(targetListeners.get("keydown") || [])) callback({{ key: "Tab", shiftKey: false, preventDefault() {{ focusPrevented++; }} }});
const focusWrapped = active === first;
disposeFocus();
const prefetchDispose = prefetchOnHover("#hover", "/chunks/page.js", 10);
for (const callback of Array.from(hoverListeners.get("mouseenter") || [])) callback();
runTimer(Array.from(timers.keys()).at(-1));
prefetchDispose();
const workerResultPromise = runWorkerTask("/worker.js", JSON.stringify({{ task: 1 }}));
worker.onmessage({{ data: {{ answer: 42 }} }});
const workerResult = await workerResultPromise;
const failedWorkerResult = await runWorkerTask("/bad-worker.js", "{{}}");
const routeLocation = useLocation();
const routeParams = useParams();
console.log(JSON.stringify({{
  visibleResult, viewportObserverDisconnected, focusPrevented, focusWrapped,
  prefetchHref: links[0].href, prefetchRel: links[0].rel, prefetchListenersReleased: Array.from(hoverListeners.values()).every((set) => set.size === 0),
  workerResult, failedWorkerResult, workerSent: worker.sent, workerTerminated: worker.terminated,
  routePath: routeLocation.pathname, routeSearch: routeLocation.search(), routeHash: routeLocation.hash(),
  routeParamsType: typeof routeParams, routeParamsSize: routeParams.size, routeParamsMissing: routeParams["id"] === undefined && routeParams.get("id") === undefined && !routeParams.has("id"),
  routeParamsKeys: routeParams.keys()
}}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(actual["visibleResult"], true);
    assert_eq!(actual["viewportObserverDisconnected"], true);
    assert_eq!(actual["focusPrevented"], 1);
    assert_eq!(actual["focusWrapped"], true);
    assert_eq!(actual["prefetchHref"], "/chunks/page.js");
    assert_eq!(actual["prefetchRel"], "prefetch");
    assert_eq!(actual["prefetchListenersReleased"], true);
    assert_eq!(actual["workerResult"]["tag"], 0);
    assert_eq!(actual["workerResult"]["value"], "{\"answer\":42}");
    assert_eq!(
        actual["failedWorkerResult"]["error"]["code"],
        "ERR_WEB_WORKER_CREATE_FAILED"
    );
    assert_eq!(actual["workerSent"], "{\"task\":1}");
    assert_eq!(actual["workerTerminated"], true);
    assert_eq!(actual["routePath"], "/");
    assert_eq!(actual["routeSearch"], "?q=tyrus");
    assert_eq!(actual["routeHash"], "#top");
    assert_eq!(actual["routeParamsType"], "object");
    assert_eq!(actual["routeParamsSize"], 0);
    assert_eq!(actual["routeParamsMissing"], true);
    assert_eq!(actual["routeParamsKeys"], serde_json::json!([]));
}

#[test]
fn audio_visualizer_and_fps_meter_draw_and_cancel_animation_frames() {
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
        r##"const frames = new Map();
let nextFrame = 1;
const requestFrame = (callback) => {{ const id = nextFrame++; frames.set(id, callback); return id; }};
const cancelFrame = (id) => frames.delete(id);
const drawCalls = [];
const ctx = {{ clearRect() {{ drawCalls.push("clear"); }}, fillRect(x, y, width, height) {{ drawCalls.push([x, y, width, height]); }} }};
const canvas = {{ width: 64, height: 32, getContext() {{ return ctx; }} }};
const audio = {{}};
let audioContextClosed = false;
let sampledFrequencies = 0;
class AudioContext {{ constructor() {{ this.destination = {{}}; }} createAnalyser() {{ return {{ fftSize: 0, get frequencyBinCount() {{ return 32; }}, getByteFrequencyData(data) {{ data.fill(128); sampledFrequencies++; }}, connect() {{}} }}; }} createMediaElementSource() {{ return {{ connect() {{}} }}; }} close() {{ audioContextClosed = true; }} }}
const document = {{ querySelector(selector) {{ return selector === "#audio" ? audio : selector === "#canvas" ? canvas : null; }} }};
const window = {{ location: {{ hash: "", pathname: "/", protocol: "https:" }}, AudioContext, requestAnimationFrame: requestFrame, cancelAnimationFrame: cancelFrame }};
let time = 0;
const performance = {{ now: () => time }};
{WEB_RUNTIME_PREAMBLE}
const disposeVisualizer = createAudioVisualizer("#audio", "#canvas", "line");
let fpsCalls = [];
const disposeFpsMeter = createFpsMeter((fps) => fpsCalls.push(fps));
const initialFrameIds = Array.from(frames.keys());
const visualizerFrame = initialFrameIds[0];
frames.delete(visualizerFrame);
const fpsFrame = initialFrameIds[1];
const currentFpsCallback = frames.get(fpsFrame);
frames.delete(fpsFrame);
if (currentFpsCallback) currentFpsCallback(0);
time = 1000;
const nextFpsFrame = Array.from(frames.keys()).at(-1);
const nextFpsCallback = frames.get(nextFpsFrame);
frames.delete(nextFpsFrame);
if (nextFpsCallback) nextFpsCallback(1000);
disposeVisualizer();
disposeFpsMeter();
console.log(JSON.stringify({{
  drawnBars: drawCalls.filter((call) => Array.isArray(call)).length,
  sampledFrequencies, audioContextClosed, fpsCalls, pendingFrames: frames.size
}}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert!(
        actual["drawnBars"].as_u64().unwrap_or_default() >= 32,
        "unexpected visualizer output: {actual}"
    );
    assert!(actual["sampledFrequencies"].as_u64().unwrap_or_default() >= 1);
    assert_eq!(actual["audioContextClosed"], true);
    assert_eq!(actual["pendingFrames"], 0);
}

#[test]
fn peer_connection_creates_descriptions_relays_events_and_closes() {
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
        r##"let connection;
class RTCPeerConnection {{ constructor(config) {{ this.config = config; connection = this; }} async createOffer() {{ return {{ type: "offer", sdp: "offer-sdp" }}; }} async createAnswer() {{ return {{ type: "answer", sdp: "answer-sdp" }}; }} async setLocalDescription(value) {{ this.local = value; }} async setRemoteDescription(value) {{ this.remote = value; }} async addIceCandidate(value) {{ this.candidate = value; }} close() {{ this.closed = true; }} }}
class RTCSessionDescription {{ constructor(value) {{ Object.assign(this, value); }} }}
class RTCIceCandidate {{ constructor(value) {{ Object.assign(this, value); }} }}
const window = {{ location: {{ hash: "", pathname: "/", protocol: "https:" }} }};
{WEB_RUNTIME_PREAMBLE}
const candidates = [];
const tracks = [];
const controller = createPeerConnection(JSON.stringify({{ iceServers: [] }}), (candidate) => candidates.push(JSON.parse(candidate)), (kind) => tracks.push(kind));
connection.onicecandidate({{ candidate: {{ candidate: "candidate:1", sdpMid: "0" }} }});
connection.ontrack({{ track: {{ kind: "video" }} }});
const offerResult = await controller("createoffer");
const answerResult = await controller("createanswer");
const offer = JSON.parse(offerResult.value);
const answer = JSON.parse(answerResult.value);
const remoteResult = await controller("setremote", JSON.stringify({{ type: "answer", sdp: "remote-sdp" }}));
const iceResult = await controller("addice", JSON.stringify({{ candidate: "candidate:2" }}));
const closeResult = await controller("close");
const invalidAction = await controller("unknown");
const invalidPayload = await controller("setremote", "{{");
console.log(JSON.stringify({{ config: connection.config, local: connection.local, remote: connection.remote, candidate: connection.candidate, candidates, tracks, offer, answer, remoteResult, iceResult, closeResult, invalidAction, invalidPayload, closed: connection.closed }}));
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
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(actual["config"]["iceServers"], serde_json::json!([]));
    assert_eq!(actual["offer"]["type"], "offer");
    assert_eq!(actual["local"]["sdp"], "answer-sdp");
    assert_eq!(actual["answer"]["type"], "answer");
    assert_eq!(actual["remote"]["sdp"], "remote-sdp");
    assert_eq!(actual["candidate"]["candidate"], "candidate:2");
    assert_eq!(actual["candidates"][0]["sdpMid"], "0");
    assert_eq!(actual["tracks"], serde_json::json!(["video"]));
    assert_eq!(actual["remoteResult"]["tag"], 0);
    assert_eq!(actual["remoteResult"]["value"], "ok");
    assert_eq!(actual["iceResult"]["tag"], 0);
    assert_eq!(actual["iceResult"]["value"], "ok");
    assert_eq!(actual["closeResult"]["value"], "closed");
    assert_eq!(
        actual["invalidAction"]["error"]["code"],
        "ERR_WEB_WEBRTC_INVALID_ACTION"
    );
    assert_eq!(
        actual["invalidPayload"]["error"]["code"],
        "ERR_WEB_WEBRTC_INVALID_PAYLOAD"
    );
    assert_eq!(actual["closed"], true);
}
