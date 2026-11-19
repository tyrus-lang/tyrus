import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const repositoryRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const projectRoot = path.resolve(process.argv[2] || path.join(repositoryRoot, "..", "tyrus-web"));
const appFile = path.join(projectRoot, "target", "web", "app.js");
const indexFile = path.join(projectRoot, "index.html");
const webServerSource = path.join(repositoryRoot, "src", "web_server", "web_server.rs");
const hasDevtoolsRuntime = fs.existsSync(appFile) && fs.readFileSync(appFile, "utf8").includes("__TYRUS_WEB_DEVTOOLS__");

if (!fs.existsSync(appFile) || !fs.existsSync(indexFile)) {
    throw new Error(`Build the web project first; expected ${appFile} and ${indexFile}.`);
}
function findBrowser() {
    const candidates = [process.env.CHROME_BIN, "google-chrome", "chromium", "chromium-browser", "chrome"]
        .filter(Boolean);
    for (const candidate of candidates) {
        if (path.isAbsolute(candidate) && fs.existsSync(candidate)) return candidate;
        const result = spawnSync("which", [candidate], { encoding: "utf8" });
        if (result.status === 0) return result.stdout.trim();
    }
    throw new Error("Set CHROME_BIN or install Google Chrome or Chromium to run the browser checks.");
}

function contentType(file) {
    switch (path.extname(file).toLowerCase()) {
        case ".html": return "text/html; charset=utf-8";
        case ".js":
        case ".mjs": return "application/javascript; charset=utf-8";
        case ".map": return "application/json; charset=utf-8";
        case ".css": return "text/css; charset=utf-8";
        case ".wasm": return "application/wasm";
        case ".png": return "image/png";
        case ".svg": return "image/svg+xml";
        default: return "application/octet-stream";
    }
}

function startProjectServer() {
    const rustSource = fs.readFileSync(webServerSource, "utf8");
    const inspectorScript = rustSource.match(/const DEV_INSPECTOR_SCRIPT: &str = r#"([\s\S]*?)"#;/)?.[1];
    if (!inspectorScript) throw new Error(`Could not read the development inspector script from ${webServerSource}.`);
    const server = http.createServer((request, response) => {
        const url = new URL(request.url || "/", "http://127.0.0.1");
        const pathname = decodeURIComponent(url.pathname);
        if (pathname === "/__tyrus/runtime.js") {
            const runtimeFile = path.join(repositoryRoot, "src", "main", "build", "web", "runtime.js");
            fs.readFile(runtimeFile, (error, contents) => {
                if (error) {
                    response.writeHead(500).end("Unable to load the Tyrus Web runtime");
                    return;
                }
                response.writeHead(200, {
                    "content-type": "application/javascript; charset=utf-8",
                    "cache-control": "no-store",
                });
                response.end(contents);
            });
            return;
        }
        if (pathname === "/__tyrus/inspector") {
            response.writeHead(200, { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" });
            response.end("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Tyrus Reactive Inspector</title></head><body><script src=\"/__tyrus/devtools.js\"></script></body></html>");
            return;
        }
        if (pathname === "/__tyrus/devtools.js") {
            response.writeHead(200, { "content-type": "application/javascript; charset=utf-8", "cache-control": "no-store" });
            response.end(inspectorScript);
            return;
        }
        const relativePath = pathname === "/" ? "/index.html" : pathname;
        const file = path.resolve(projectRoot, `.${relativePath}`);
        if (!file.startsWith(`${projectRoot}${path.sep}`)) {
            response.writeHead(403).end("Forbidden");
            return;
        }
        fs.readFile(file, (error, contents) => {
            if (error) {
                response.writeHead(404).end("Not Found");
                return;
            }
            response.writeHead(200, {
                "content-type": contentType(file),
                "cache-control": "no-store",
            });
            if (relativePath === "/index.html") {
                const snapshotFallback = hasDevtoolsRuntime
                    ? ""
                    : "<script>window.__TYRUS_WEB_DEVTOOLS__ ??= { snapshot: () => ({ route: location.pathname, signals: [], effects: [], owners: [], resources: [], warnings: [], timeline: [] }) };</script>";
                contents = Buffer.from(contents.toString().replace(
                    "</body>",
                    `${snapshotFallback}<script src=\"/__tyrus/devtools.js\"></script></body>`,
                ));
            }
            response.end(contents);
        });
    });
    return new Promise((resolve, reject) => {
        server.once("error", reject);
        server.listen(0, "127.0.0.1", () => resolve(server));
    });
}

class DevToolsClient {
    constructor(socket) {
        this.socket = socket;
        this.nextId = 1;
        this.pending = new Map();
        this.listeners = new Map();
        socket.addEventListener("message", event => {
            const message = JSON.parse(event.data);
            if (message.id && this.pending.has(message.id)) {
                const pending = this.pending.get(message.id);
                this.pending.delete(message.id);
                if (message.error) pending.reject(new Error(message.error.message));
                else pending.resolve(message.result);
                return;
            }
            for (const listener of this.listeners.get(message.method) || []) listener(message.params);
        });
    }

    static async connect(url) {
        const socket = new WebSocket(url);
        await new Promise((resolve, reject) => {
            socket.addEventListener("open", resolve, { once: true });
            socket.addEventListener("error", reject, { once: true });
        });
        return new DevToolsClient(socket);
    }

    on(method, listener) {
        if (!this.listeners.has(method)) this.listeners.set(method, new Set());
        this.listeners.get(method).add(listener);
    }

    send(method, params = {}) {
        const id = this.nextId++;
        const result = new Promise((resolve, reject) => this.pending.set(id, { resolve, reject }));
        this.socket.send(JSON.stringify({ id, method, params }));
        return result;
    }

    async evaluate(expression) {
        const response = await this.send("Runtime.evaluate", { expression, returnByValue: true });
        if (response.exceptionDetails) throw new Error(response.exceptionDetails.text);
        return response.result.value;
    }

    close() {
        this.socket.close();
    }
}

async function waitFor(predicate, label, timeoutMs = 8000) {
    const deadline = Date.now() + timeoutMs;
    while (Date.now() < deadline) {
        if (await predicate()) return;
        await delay(50);
    }
    throw new Error(`Timed out waiting for ${label}.`);
}

async function findShadowButton(client, label) {
    const { nodes } = await client.send("DOM.getFlattenedDocument", { depth: -1, pierce: true });
    for (const node of nodes) {
        if (node.nodeName !== "BUTTON") continue;
        const described = await client.send("DOM.describeNode", { nodeId: node.nodeId, depth: 2, pierce: true });
        if (JSON.stringify(described.node).includes(label)) return node.nodeId;
    }
    return null;
}

async function clickNode(client, nodeId) {
    const { model } = await client.send("DOM.getBoxModel", { nodeId });
    const quad = model.content;
    const x = (quad[0] + quad[2] + quad[4] + quad[6]) / 4;
    const y = (quad[1] + quad[3] + quad[5] + quad[7]) / 4;
    await client.send("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button: "left", clickCount: 1 });
    await client.send("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button: "left", clickCount: 1 });
}

function requestUrls(events, pattern) {
    return events
        .filter(event => event.method === "Network.requestWillBeSent" && pattern.test(event.params.request.url))
        .map(event => event.params.request.url);
}

const profileRoot = fs.mkdtempSync(path.join(os.tmpdir(), "tyrus-web-browser-"));
const chromePath = findBrowser();
const chrome = spawn(chromePath, [
    "--headless=new",
    "--no-sandbox",
    "--disable-dev-shm-usage",
    "--disable-gpu",
    "--disable-background-networking",
    "--disable-extensions",
    "--no-first-run",
    "--no-default-browser-check",
    "--remote-debugging-port=0",
    "--remote-allow-origins=*",
    `--user-data-dir=${profileRoot}`,
    "about:blank",
], { stdio: "ignore" });

let server;
let client;
try {
    server = await startProjectServer();
    const activePortFile = path.join(profileRoot, "DevToolsActivePort");
    await waitFor(() => fs.existsSync(activePortFile) || chrome.exitCode !== null, "Chrome DevTools endpoint");
    if (chrome.exitCode !== null) throw new Error(`Chrome exited with status ${chrome.exitCode}.`);
    const browserPort = Number(fs.readFileSync(activePortFile, "utf8").split("\n")[0]);
    const targetResponse = await fetch(`http://127.0.0.1:${browserPort}/json/new?about:blank`, { method: "PUT" });
    if (!targetResponse.ok) throw new Error(`Chrome could not create a test page: HTTP ${targetResponse.status}.`);
    const target = await targetResponse.json();
    client = await DevToolsClient.connect(target.webSocketDebuggerUrl);
    const events = [];
    client.on("Network.requestWillBeSent", params => events.push({ method: "Network.requestWillBeSent", params }));
    client.on("Network.responseReceived", params => events.push({ method: "Network.responseReceived", params }));
    client.on("Network.loadingFailed", params => events.push({ method: "Network.loadingFailed", params }));
    client.on("Runtime.exceptionThrown", params => events.push({ method: "Runtime.exceptionThrown", params }));
    client.on("Runtime.consoleAPICalled", params => events.push({ method: "Runtime.consoleAPICalled", params }));
    client.on("Log.entryAdded", params => events.push({ method: "Log.entryAdded", params }));
    client.on("Page.exceptionThrown", params => events.push({ method: "Page.exceptionThrown", params }));
    await client.send("Log.enable");
    await client.send("Page.enable");
    await client.send("Network.enable");
    await client.send("Network.setCacheDisabled", { cacheDisabled: true });
    await client.send("Runtime.enable");
    await client.send("DOM.enable");
    const origin = `http://127.0.0.1:${server.address().port}`;
    await client.send("Page.navigate", { url: `${origin}/` });
    try {
        await waitFor(async () => (await client.evaluate("document.body.innerText.includes('Signal: Mutable State')")), "initial route chunk");
    } catch (error) {
        const startupState = await client.evaluate("JSON.stringify({ path: location.pathname, text: document.body.innerText })");
        const exceptions = events.filter(event => event.method === "Runtime.exceptionThrown" || event.method === "Page.exceptionThrown");
        throw new Error(`${error.message} Browser startup state: ${startupState}. Exceptions: ${JSON.stringify(exceptions)}`);
    }

    await client.evaluate("window.__tyrusOldCounterButton = [...document.querySelectorAll('button')].find(button => button.textContent.trim() === 'count++'); window.__tyrusOldCounterCard = window.__tyrusOldCounterButton.closest('.counter-card');");
    await client.evaluate("[...document.querySelectorAll('button')].find(button => button.textContent.trim() === 'count++').click()");
    await waitFor(async () => (await client.evaluate("document.body.innerText.includes('Current value: 1')")), "real DOM signal update from a click handler");
    assert((await client.evaluate("document.body.innerText.includes('Current value: 1')")), "a click handler should update the subscribed DOM node");
    const inspectorSnapshot = JSON.parse(await client.evaluate("JSON.stringify(window.__TYRUS_WEB_DEVTOOLS__.snapshot())"));
    if (hasDevtoolsRuntime) {
        assert(inspectorSnapshot.signals.some(signal => signal.location?.file?.startsWith("src/") && signal.location.generated?.file && signal.location.line > 0 && signal.location.column > 0), `the development runtime should resolve signal positions from app.js to Tyrus sources: ${JSON.stringify(inspectorSnapshot.signals.map(signal => signal.location))}`);
    }

    const initialChunkUrls = requestUrls(events, /\/chunks\//);
    assert(initialChunkUrls.some(url => /SignalPage-.*\.js$/.test(url)), "the active initial route should load its chunk");
    assert(!initialChunkUrls.some(url => /ComputedPage|InspectorPage|EffectPage|FetchPage/.test(url)), "unvisited route chunks must stay out of the initial load");

    await client.send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: "Y", code: "KeyY", modifiers: 9 });
    await client.send("Input.dispatchKeyEvent", { type: "keyUp", key: "Y", code: "KeyY", modifiers: 9 });
    const detachedButton = await findShadowButton(client, "Open separate window");
    assert(detachedButton, "the floating inspector should offer a separate-window control");
    await clickNode(client, detachedButton);
    let inspectorTarget;
    await waitFor(async () => {
        const response = await fetch(`http://127.0.0.1:${browserPort}/json/list`);
        const targets = await response.json();
        inspectorTarget = targets.find(item => item.type === "page" && item.url.includes("/__tyrus/inspector"));
        return Boolean(inspectorTarget);
    }, "separate inspector window");
    const inspectorClient = await DevToolsClient.connect(inspectorTarget.webSocketDebuggerUrl);
    try {
        await inspectorClient.send("Runtime.enable");
        const separatePanel = await inspectorClient.evaluate("JSON.stringify({ path: location.pathname, hasHost: Boolean(document.getElementById('__tyrus_devtools_host')), sourceConnected: typeof window.opener?.__TYRUS_WEB_DEVTOOLS__?.snapshot === 'function', width: document.getElementById('__tyrus_devtools_host')?.getBoundingClientRect().width, height: document.getElementById('__tyrus_devtools_host')?.getBoundingClientRect().height, viewportWidth: innerWidth, viewportHeight: innerHeight })");
        const panelState = JSON.parse(separatePanel);
        assert.equal(panelState.path, "/__tyrus/inspector");
        assert(panelState.hasHost && panelState.sourceConnected, "the detached inspector should read the opener runtime snapshot");
        assert(panelState.width >= panelState.viewportWidth - 1 && panelState.height >= panelState.viewportHeight - 1, "the separate panel should fill its own viewport");
        await inspectorClient.evaluate("window.close()");
    } finally {
        inspectorClient.close();
    }
    await client.send("Page.bringToFront");
    await client.send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: "Y", code: "KeyY", modifiers: 9 });
    await client.send("Input.dispatchKeyEvent", { type: "keyUp", key: "Y", code: "KeyY", modifiers: 9 });
    await delay(100);

    await client.send("Runtime.evaluate", {
        expression: `(() => { const link = [...document.querySelectorAll('a')].find(item => item.getAttribute('href') === '/inspector'); const box = link.getBoundingClientRect(); return window.__tyrusBrowserTestHover = { x: box.x + box.width / 2, y: box.y + box.height / 2 }; })()`,
    });
    const hover = await client.evaluate("window.__tyrusBrowserTestHover");
    await client.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: hover.x, y: hover.y });
    await waitFor(() => requestUrls(events, /InspectorPage-.*\.js$/).length === 1, "inspector prefetch");
    await waitFor(() => requestUrls(events, /InspectorPage-.*\.css$/).length === 1, "inspector stylesheet prefetch");
    await client.evaluate("[...document.querySelectorAll('a')].find(item => item.getAttribute('href') === '/inspector').click()");
    await waitFor(async () => (await client.evaluate("location.pathname === '/inspector' && document.body.innerText.includes('Reactive Inspector')")), "inspector route render");
    if (hasDevtoolsRuntime) {
        const routeLocations = JSON.parse(await client.evaluate("JSON.stringify(window.__TYRUS_WEB_DEVTOOLS__.snapshot().signals.map(signal => signal.location))"));
        assert(routeLocations.some(location => location.file === "src/pages/InspectorPage.tyr" && location.generated?.file?.includes("/chunks/")), `the inspector should map lazy route chunk positions back to their Tyrus page: ${JSON.stringify(routeLocations)}`);
    }
    const removedRouteState = await client.evaluate("(() => { const detached = !window.__tyrusOldCounterButton.isConnected; window.__tyrusOldCounterButton.click(); return { detached, text: window.__tyrusOldCounterCard.innerText }; })()");
    assert(removedRouteState.detached, "the prior route DOM should be detached after navigation");
    assert(removedRouteState.text.includes("Current value: 1"), "events from a removed route should no longer update its local signal DOM");
    assert.equal(requestUrls(events, /InspectorPage-.*\.js$/).length, 1, "navigation should reuse the prefetched JavaScript chunk");
    assert.equal(requestUrls(events, /InspectorPage-.*\.css$/).length, 1, "navigation should reuse the prefetched stylesheet");

    await client.evaluate("[...document.querySelectorAll('a')].find(item => item.getAttribute('href') === '/').click()");
    await waitFor(async () => (await client.evaluate("location.pathname === '/' && document.body.innerText.includes('Current value: 0')")), "route remount with fresh local state");

    await client.evaluate("[...document.querySelectorAll('a')].find(item => item.getAttribute('href') === '/nested/tyrus/projects/web/tasks/routing').click()");
    await waitFor(async () => (await client.evaluate("location.pathname === '/nested/tyrus/projects/web/tasks/routing' && document.body.innerText.includes('Task: routing in web / tyrus')")), "three-level nested route rendering and merged route parameters");
    assert((await client.evaluate("document.body.innerText.includes('Organization: tyrus') && document.body.innerText.includes('Project: web')")), "nested layouts should render the complete matched route chain");
    await client.evaluate("[...document.querySelectorAll('a')].find(item => item.getAttribute('href') === '/').click()");
    await waitFor(async () => (await client.evaluate("location.pathname === '/' && document.body.innerText.includes('Current value: 0') && !document.body.innerText.includes('Organization: tyrus')")), "nested route owner disposal on navigation");

    let computedAttempts = 0;
    const handledRequests = new Set();
    client.on("Fetch.requestPaused", params => {
        if (!params.request.url.includes("ComputedPage") || handledRequests.has(params.requestId)) return;
        handledRequests.add(params.requestId);
        computedAttempts++;
        const command = computedAttempts === 1 ? "Fetch.failRequest" : "Fetch.continueRequest";
        const arguments_ = computedAttempts === 1
            ? { requestId: params.requestId, errorReason: "Failed" }
            : { requestId: params.requestId };
        client.send(command, arguments_).catch(error => console.error(error.message));
    });
    await client.send("Fetch.enable", {
        patterns: [{ urlPattern: "*ComputedPage*.js*", requestStage: "Request" }],
    });
    await client.evaluate("[...document.querySelectorAll('a')].find(item => item.getAttribute('href') === '/computed').click()");
    await waitFor(async () => (await client.evaluate("document.body.innerText.includes('Unable to load this page')")), "recoverable chunk error");
    await client.evaluate("document.querySelector('.tyrus-route-load-error button').click()");
    await waitFor(async () => (await client.evaluate("document.body.innerText.includes('Auto-Cached Values')")), "chunk retry render");
    assert.equal(computedAttempts, 2, "the failed chunk should be requested once more after retry");
    assert.equal(requestUrls(events, /ComputedPage-.*\.js$/).length, 2, "the browser should request one failed chunk and one retry");

    await client.evaluate("[...document.querySelectorAll('a')].find(item => item.getAttribute('href') === '/list').click()");
    await waitFor(async () => (await client.evaluate("location.pathname === '/list' && document.body.innerText.includes('Learn Tyrus signals')")), "keyed list route render");
    const keyedListActions = await client.evaluate(`(() => {
        const row = [...document.querySelectorAll('.todo-item')].find(item => item.innerText.includes('Learn Tyrus signals'));
        const checkbox = row?.querySelector('input[type="checkbox"]');
        if (!checkbox) throw new Error('the keyed todo row should render its checkbox');
        checkbox.click();
        const reverse = [...document.querySelectorAll('button')].find(item => item.innerText.includes('Reverse (Tracked Task)'));
        reverse?.click();
        return { checked: checkbox.checked, reverseFound: Boolean(reverse) };
    })()`);
    assert(keyedListActions.checked, "the keyed todo row should update its local signal before reordering");
    assert(keyedListActions.reverseFound, "the keyed list should expose the reverse action");
    await waitFor(async () => (await client.evaluate("document.querySelector('.todo-item .todo-text')?.textContent === 'Compile WebAssembly'")), `keyed list reorder ${JSON.stringify(keyedListActions)}`);
    const keyedRowsAfterReorder = JSON.parse(await client.evaluate(`JSON.stringify([...document.querySelectorAll('.todo-item')].map(row => ({
        text: row.querySelector('.todo-text')?.textContent,
        index: row.querySelector('.todo-index')?.textContent,
        checked: row.querySelector('input[type="checkbox"]')?.checked
    })))`));
    const retainedCheckedRow = keyedRowsAfterReorder.find(row => row.text === "Learn Tyrus signals");
    assert.equal(keyedRowsAfterReorder[0].text, "Compile WebAssembly", "the route should reverse the keyed row order");
    assert.equal(retainedCheckedRow?.index, "2", "the keyed row should receive its updated index after reordering");
    assert.equal(retainedCheckedRow?.checked, true, "a keyed component should keep its local signal and handler state after reordering");
    await client.evaluate(`(() => {
        window.__tyrusRemovedKeyedRow = [...document.querySelectorAll('.todo-item')].find(item => item.innerText.includes('Learn Tyrus signals'));
        [...document.querySelectorAll('button')].find(item => item.innerText.trim() === 'Clear All')?.click();
    })()`);
    await waitFor(async () => (await client.evaluate("document.querySelectorAll('.todo-item').length === 0")), "keyed item removal");
    const removedKeyedRowState = await client.evaluate(`(() => {
        window.__tyrusRemovedKeyedRow?.querySelector('input[type="checkbox"]')?.click();
        return { detached: window.__tyrusRemovedKeyedRow?.isConnected === false, rowCount: document.querySelectorAll('.todo-item').length };
    })()`);
    assert.equal(removedKeyedRowState.detached, true, "removed keyed rows should detach from the DOM");
    assert.equal(removedKeyedRowState.rowCount, 0, "events from removed keyed rows should not restore them");

    await client.evaluate(`(() => {
        const descriptor = Object.getOwnPropertyDescriptor(Element.prototype, 'innerHTML');
        window.__tyrusInnerHtmlDescriptor = descriptor;
        Object.defineProperty(Element.prototype, 'innerHTML', {
            configurable: descriptor.configurable,
            enumerable: descriptor.enumerable,
            get: descriptor.get,
            set(value) {
                if (trustedTypes?.isHTML) window.__tyrusSafeHtmlWasTrusted = window.__tyrusSafeHtmlWasTrusted === true || trustedTypes.isHTML(value);
                return descriptor.set.call(this, value);
            }
        });
    })()`);
    await client.evaluate("[...document.querySelectorAll('a')].find(item => item.getAttribute('href') === '/safe-html').click()");
    await waitFor(async () => (await client.evaluate("location.pathname === '/safe-html' && document.querySelector('.safe-html-sanitized strong')?.textContent === 'Allowed formatting'")), "SafeHtml route and sanitized markup render");
    const safeHtmlBrowserCheck = await client.evaluate(`(() => {
        const sanitized = document.querySelector('.safe-html-sanitized');
        const escaped = document.querySelector('.safe-html-escaped');
        const result = {
            hasTrustedTypes: typeof trustedTypes !== 'undefined',
            rawHtmlSinkReceivedTrustedValue: window.__tyrusSafeHtmlWasTrusted === true,
            sanitizedMarkup: sanitized.innerHTML,
            executableImageHandlerRemoved: sanitized.querySelector('img')?.hasAttribute('onerror') !== true,
            unsafeLinkRemoved: sanitized.querySelector('a[href^="javascript:"]') === null,
            escapedMarkupIsText: escaped.textContent === '<strong>Rendered as text</strong>'
        };
        Object.defineProperty(Element.prototype, 'innerHTML', window.__tyrusInnerHtmlDescriptor);
        return result;
    })()`);
    assert(safeHtmlBrowserCheck.hasTrustedTypes, "Chrome should expose Trusted Types for the SafeHtml check");
    assert(safeHtmlBrowserCheck.rawHtmlSinkReceivedTrustedValue, "unsafeRawHtml should pass TrustedHTML to the DOM sink");
    assert(safeHtmlBrowserCheck.executableImageHandlerRemoved, "the sanitizer should remove the executable image handler");
    assert(safeHtmlBrowserCheck.unsafeLinkRemoved, "the sanitizer should remove the unsafe URL");
    assert(safeHtmlBrowserCheck.escapedMarkupIsText, "the text constructor should preserve markup as text");

    assert(await client.evaluate("[...document.querySelectorAll('a')].some(item => item.getAttribute('href') === '/lifecycle')"), "the navigation should expose the lifecycle route");
    await client.evaluate("[...document.querySelectorAll('a')].find(item => item.getAttribute('href') === '/lifecycle').click()");
    await waitFor(async () => (await client.evaluate("location.pathname === '/lifecycle' && document.querySelector('.lifecycle-card') !== null")), "Show owner lifecycle route render");
    assert(await client.evaluate("document.body.innerText.includes('Component owner disposal')"), "the lifecycle route should render its Show owner demo");
    await client.evaluate(`(() => {
        const ownerCard = [...document.querySelectorAll('.lifecycle-info-box')].find(item => item.innerText.includes('Component owner disposal'));
        window.__tyrusFirstShowChild = ownerCard?.querySelector('span.stat-val-text');
        [...ownerCard.querySelectorAll('button')].find(item => item.innerText.includes('Toggle scoped child'))?.click();
    })()`);
    await waitFor(async () => (await client.evaluate("[...document.querySelectorAll('.lifecycle-info-box')].some(item => item.innerText.includes('Cleanup calls: 1'))")), "Show child cleanup after hiding its branch");
    const showOwnerRemount = await client.evaluate(`(() => {
        const ownerCard = [...document.querySelectorAll('.lifecycle-info-box')].find(item => item.innerText.includes('Component owner disposal'));
        const oldChildConnected = window.__tyrusFirstShowChild?.isConnected === true;
        [...ownerCard.querySelectorAll('button')].find(item => item.innerText.includes('Toggle scoped child'))?.click();
        return { oldChildConnected };
    })()`);
    await waitFor(async () => (await client.evaluate("[...document.querySelectorAll('.lifecycle-info-box')].some(item => item.innerText.includes('This component owns its cleanup callback.'))")), "Show child remount");
    const showOwnerReturn = await client.evaluate(`(() => {
        const ownerCard = [...document.querySelectorAll('.lifecycle-info-box')].find(item => item.innerText.includes('Component owner disposal'));
        const remountedChild = ownerCard?.querySelector('span.stat-val-text');
        const freshBranch = remountedChild !== window.__tyrusFirstShowChild;
        [...ownerCard.querySelectorAll('button')].find(item => item.innerText.includes('Toggle scoped child'))?.click();
        return { freshBranch };
    })()`);
    assert(showOwnerRemount.oldChildConnected === false, "Show should detach the old branch before remounting it");
    await waitFor(async () => (await client.evaluate("[...document.querySelectorAll('.lifecycle-info-box')].some(item => item.innerText.includes('Cleanup calls: 2'))")), "Show owner cleanup after returning and hiding again");
    assert(showOwnerReturn.freshBranch, "Show should create a fresh child branch after returning");

    const nestedKeyedComponentsResponse = await client.send("Runtime.evaluate", {
        expression: `(async () => {
        const { For, mount, onCleanup, signal } = await import("/__tyrus/runtime.js");
        const root = document.createElement("div");
        document.body.append(root);
        const [items, setItems] = signal([
            { id: "first", label: "First" },
            { id: "second", label: "Second" },
        ]);
        const cleanups = [];
        const Child = props => {
            const [count, setCount] = signal(0);
            onCleanup(() => cleanups.push(props.id));
            return { tag: "button", props: { onClick: () => setCount(value => value + 1) }, children: [props.label + ":" + String(count())], __isVNode: true };
        };
        const Row = props => ({
            tag: "section",
            props: { class: "browser-keyed-row" },
            children: [{ tag: Child, props: { id: props.item.id, label: props.item.label }, children: [], __isVNode: true }],
            __isVNode: true,
        });
        const dispose = mount(root, For({ get each() { return items(); }, keyBy: "id" }, [
            (item, index) => ({ tag: Row, props: { item, index }, children: [], __isVNode: true }),
        ]));
        const firstRow = root.querySelector(".browser-keyed-row");
        const firstButton = firstRow.querySelector("button");
        firstButton.click();
        setItems([{ id: "second", label: "Second" }, { id: "first", label: "Updated" }]);
        const retainedRow = root.querySelectorAll(".browser-keyed-row")[1];
        const retainedButton = retainedRow.querySelector("button");
        const preservedAfterReorder = retainedRow === firstRow && retainedButton === firstButton && retainedButton.textContent === "Updated:1";
        retainedButton.click();
        const signalUpdatedDom = retainedButton.textContent === "Updated:2";
        setItems([{ id: "second", label: "Second" }]);
        const disposedOnRemoval = !firstRow.isConnected && cleanups.join(",") === "first";
        dispose();
        root.remove();
        return { preservedAfterReorder, signalUpdatedDom, disposedOnRemoval };
    })()`,
        returnByValue: true,
        awaitPromise: true,
    });
    if (nestedKeyedComponentsResponse.exceptionDetails) throw new Error(nestedKeyedComponentsResponse.exceptionDetails.text);
    const nestedKeyedComponents = nestedKeyedComponentsResponse.result.value;
    assert.equal(nestedKeyedComponents.preservedAfterReorder, true, "nested keyed components should preserve DOM and local signal state when parent props and row order change");
    assert.equal(nestedKeyedComponents.signalUpdatedDom, true, "a nested component signal should update its own real DOM");
    assert.equal(nestedKeyedComponents.disposedOnRemoval, true, "removing a keyed row should dispose its nested component owner once");

    const suspenseResponse = await client.send("Runtime.evaluate", {
        expression: `(async () => {
        const { Suspense, effect, h, mount, onCleanup, onMount, signal } = await import("/__tyrus/runtime.js");
        const root = document.createElement("div");
        document.body.append(root);
        const deferred = () => {
            let resolve;
            const promise = new Promise(done => resolve = done);
            return { promise, resolve };
        };
        const eventWork = deferred();
        const mountWork = deferred();
        const effectWork = deferred();
        let fallbackCleanups = 0;
        let contentCleanups = 0;
        const Fallback = () => {
            onCleanup(() => fallbackCleanups++);
            return h("p", {}, "waiting");
        };
        const Content = () => {
            const [effectStarted, setEffectStarted] = signal(false);
            onCleanup(() => contentCleanups++);
            effect(() => effectStarted() ? effectWork.promise : undefined);
            onMount(() => mountWork.promise);
            return h("button", { onClick: () => { setEffectStarted(true); return eventWork.promise; } }, "ready");
        };
        const dispose = mount(root, Suspense({ fallback: Fallback }, [h(Content, {})]));
        const initialContentVisible = root.textContent === "ready";
        root.querySelector("button").click();
        const fallbackVisibleAfterEventPromise = root.textContent === "waiting";
        eventWork.resolve();
        await Promise.resolve();
        await Promise.resolve();
        mountWork.resolve();
        await Promise.resolve();
        await Promise.resolve();
        const fallbackRemainsWhileEffectWorkPending = root.textContent === "waiting";
        effectWork.resolve();
        await Promise.resolve();
        await Promise.resolve();
        const contentRestored = root.textContent === "ready";
        const fallbackDisposed = fallbackCleanups;
        dispose();
        root.remove();
        return { initialContentVisible, fallbackVisibleAfterEventPromise, fallbackRemainsWhileEffectWorkPending, contentRestored, fallbackDisposed, contentDisposed: contentCleanups };
    })()`,
        returnByValue: true,
        awaitPromise: true,
    });
    if (suspenseResponse.exceptionDetails) throw new Error(suspenseResponse.exceptionDetails.text);
    const suspenseLifecycle = suspenseResponse.result.value;
    assert.equal(suspenseLifecycle.initialContentVisible, true, "Suspense should initially render its content in Chrome");
    assert.equal(suspenseLifecycle.fallbackVisibleAfterEventPromise, true, "Suspense should show the fallback for a pending descendant event Promise");
    assert.equal(suspenseLifecycle.fallbackRemainsWhileEffectWorkPending, true, "Suspense should keep the fallback visible until concurrent onMount and effect Promises settle");
    assert.equal(suspenseLifecycle.contentRestored, true, "Suspense should restore content after all tracked Promises settle");
    assert.equal(suspenseLifecycle.fallbackDisposed, 1, "Suspense should dispose the fallback owner when content returns");
    assert.equal(suspenseLifecycle.contentDisposed, 1, "unmounting Suspense should dispose its retained content owner once");

    await client.evaluate("[...document.querySelectorAll('a')].find(item => item.getAttribute('href') === '/dynamic').click()");
    try {
        await waitFor(async () => (await client.evaluate("location.pathname === '/dynamic' && document.querySelector('.widget-summary') !== null")), "Dynamic component initial branch");
    } catch (error) {
        const dynamicRequests = requestUrls(events, /DynamicPage-.*\.js$/);
        const dynamicPath = dynamicRequests.at(-1) ? new URL(dynamicRequests.at(-1)).pathname : "";
        const importResult = dynamicPath ? await client.send("Runtime.evaluate", { expression: `import(${JSON.stringify(dynamicPath)}).then(module => JSON.stringify(Object.keys(module))).catch(error => error.stack || String(error))`, returnByValue: true, awaitPromise: true }) : null;
        const dynamicText = await client.evaluate("JSON.stringify({ text: document.body.innerText, html: document.querySelector('.dynamic-container')?.innerHTML })");
        throw new Error(`${error.message} Dynamic route state: ${dynamicText}. Import result: ${importResult?.result?.value}.`);
    }
    await client.evaluate(`(() => {
        window.__tyrusFirstSummaryWidget = document.querySelector('.widget-summary');
        [...document.querySelectorAll('button')].find(item => item.innerText.trim() === 'Metrics')?.click();
    })()`);
    await waitFor(async () => (await client.evaluate("document.querySelector('.widget-metrics') !== null")), "Dynamic component branch switch");
    const dynamicBranchDetached = await client.evaluate("window.__tyrusFirstSummaryWidget?.isConnected === false && document.querySelector('.widget-summary') === null");
    await client.evaluate("[...document.querySelectorAll('button')].find(item => item.innerText.trim() === 'Summary')?.click()");
    await waitFor(async () => (await client.evaluate("document.querySelector('.widget-summary') !== null")), "Dynamic component branch return");
    assert.equal(dynamicBranchDetached, true, "Dynamic should remove the prior widget when switching branches");
    assert.equal(await client.evaluate("window.__tyrusFirstSummaryWidget !== document.querySelector('.widget-summary')"), true, "Dynamic should create a fresh widget after returning");

    await client.evaluate("[...document.querySelectorAll('a')].find(item => item.getAttribute('href') === '/fetch').click()");
    try {
        await waitFor(async () => (await client.evaluate("location.pathname === '/fetch' && document.querySelectorAll('.post-card').length > 0")), "Switch and Match initial branch");
    } catch (error) {
        const state = await client.evaluate("JSON.stringify({ path: location.pathname, text: document.body.innerText, posts: document.querySelectorAll('.post-card').length })");
        const fetchEvents = events
            .filter(event => event.params?.request?.url || event.params?.response?.url)
            .map(event => ({ method: event.method, url: event.params.request?.url || event.params.response?.url, status: event.params.response?.status }));
        const browserErrors = events.filter(event => ["Runtime.exceptionThrown", "Runtime.consoleAPICalled", "Log.entryAdded", "Page.exceptionThrown"].includes(event.method));
        const chunkUrl = fetchEvents.find(event => event.url?.includes("/FetchPage-") && event.url.endsWith(".js"))?.url;
        const importResult = chunkUrl
            ? await client.send("Runtime.evaluate", { expression: `import(${JSON.stringify(chunkUrl)}).then(module => JSON.stringify(Object.keys(module))).catch(error => error.stack || String(error))`, returnByValue: true, awaitPromise: true })
            : null;
        throw new Error(`${error.message} Fetch route state: ${state}. Recent network events: ${JSON.stringify(fetchEvents.slice(-30))}. Browser errors: ${JSON.stringify(browserErrors)}. Chunk import: ${importResult?.result?.value}.`);
    }
    await client.evaluate("[...document.querySelectorAll('.filter-tabs button')].find(item => item.innerText.trim() === 'Guides')?.click()");
    await waitFor(async () => (await client.evaluate("document.querySelector('.filter-notice')?.textContent.includes('guide') === true")), "Switch and Match guide branch");
    const switchBranchValid = await client.evaluate("[...document.querySelectorAll('.post-tag')].every(tag => tag.textContent.trim() === 'guide')");
    await client.evaluate("[...document.querySelectorAll('.filter-tabs button')].find(item => item.innerText.trim() === 'Community Posts')?.click()");
    await waitFor(async () => (await client.evaluate("![...document.querySelectorAll('.post-tag')].some(tag => tag.textContent.trim() === 'guide')")), "Switch and Match community branch");
    assert.equal(switchBranchValid, true, "Switch should render only the selected Match branch");

    await client.evaluate("[...document.querySelectorAll('a')].find(item => item.getAttribute('href') === '/device').click()");
    await waitFor(async () => (await client.evaluate("location.pathname === '/device' && document.body.innerText.includes('IndexedDB Client Persistence')")), "IndexedDB example route render");
    await client.evaluate("[...document.querySelectorAll('button')].find(item => item.innerText.includes('Store and Read Record')).click()");
    await waitFor(async () => (await client.evaluate("document.body.innerText.includes('Record Count: 1') && document.body.innerText.includes('Record stored and read back')")), "IndexedDB store, read, list and count");
    await client.evaluate("[...document.querySelectorAll('button')].find(item => item.innerText.includes('Delete Sample Record')).click()");
    await waitFor(async () => (await client.evaluate("document.body.innerText.includes('Record Count: 0') && document.body.innerText.includes('Sample record deleted')")), "IndexedDB delete and count");
    await client.evaluate("[...document.querySelectorAll('button')].find(item => item.innerText.includes('Store and Read Record')).click()");
    await waitFor(async () => (await client.evaluate("document.body.innerText.includes('Record Count: 1')")), "IndexedDB second record write");
    await client.evaluate("[...document.querySelectorAll('button')].find(item => item.innerText.includes('Clear IndexedDB Store')).click()");
    await waitFor(async () => (await client.evaluate("document.body.innerText.includes('Record Count: 0') && document.body.innerText.includes('Storage cleared') && document.body.innerText.includes('No keys stored')")), "IndexedDB clear and empty-key fallback");
    assert((await client.evaluate("document.body.innerText.includes('Profile: Tyrus User')")), "the deep store should render its initial nested value");
    await client.evaluate("[...document.querySelectorAll('button')].find(item => item.innerText.includes('Mutate Reactive Store')).click()");
    await waitFor(async () => (await client.evaluate("document.body.innerText.includes('Profile: Grace Hopper')")), "nested store mutation updating the real DOM");
    assert((await client.evaluate("document.body.innerText.includes('Nested object mutation was observed by the reactive store')")), "the store demo should report the nested mutation");
    assert(!events.some(event => event.method === "Runtime.exceptionThrown" || event.method === "Page.exceptionThrown"), "the browser should not report uncaught exceptions");

    const sourceMapSummary = hasDevtoolsRuntime ? "source maps for app and route chunks" : "non-instrumented app path";
    console.log(`Browser checks passed: signal-driven DOM updates, route owner disposal and remount, three-level nested outlets and merged route parameters, Show/Switch/Dynamic owner branch round-trips, keyed list identity, nested keyed component state and cleanup, Suspense fallback/content transitions and owner disposal for concurrent event/onMount/effect Promises, index updates and removal, typed SafeHtml and Trusted Types DOM insertion, IndexedDB store/read/list/count/delete/clear, nested reactive store mutation in the real DOM, ${sourceMapSummary}, initial chunk isolation, prefetch reuse, recoverable failure, retry, and the separate inspector window.`);
} finally {
    client?.close();
    server?.close();
    chrome.kill("SIGTERM");
    await Promise.race([
        new Promise(resolve => chrome.once("exit", resolve)),
        delay(2000),
    ]);
    for (let attempt = 0; attempt < 5; attempt++) {
        try {
            fs.rmSync(profileRoot, { recursive: true, force: true, maxRetries: 3, retryDelay: 100 });
            break;
        } catch (error) {
            if (attempt === 4) throw error;
            await delay(100);
        }
    }
}
