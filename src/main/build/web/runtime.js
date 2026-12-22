// --- Tyrus Web Reactive Runtime ---
let currentEffect = null;
let currentOwner = null;
let currentComponentState = null;
let currentNestedComponentContext = null;
let currentErrorBoundary = null;
let currentSuspense = null;
let isBatching = false;
const batchedSubscribers = new Set();
const __tyrus_signal_registry = new Set();
const __tyrus_dom_event_state = new WeakMap();
const __tyrus_dom_unpatchable = new WeakSet();
const __tyrus_owned_timers = new Map();
let __tyrus_owned_a11y_region = null;
let __tyrus_owned_a11y_region_refs = 0;

export function batch(fn) {
    if (isBatching) {
        return fn();
    }
    isBatching = true;
    try {
        return fn();
    } finally {
        isBatching = false;
        const toRun = Array.from(batchedSubscribers);
        batchedSubscribers.clear();
        for (const sub of toRun) {
            sub.run();
        }
    }
}

export function untrack(fn) {
    const prev = currentEffect;
    currentEffect = null;
    try {
        return fn();
    } finally {
        currentEffect = prev;
    }
}

function createOwner(parent = currentOwner) {
    const owner = { parent, children: new Set(), cleanups: [], disposed: false };
    if (parent && !parent.disposed) parent.children.add(owner);
    return owner;
}

/**
 * The owner of the component an element belongs to. A component kept by a list
 * replaces the owner of its output on every render, and what one of its event
 * handlers starts has to outlive that.
 */
function componentOwnerOf(owner) {
    for (let current = owner; current; current = current.parent) {
        if (current.component && !current.component.disposed) return current.component;
    }
    return owner;
}

function disposeOwner(owner) {
    if (!owner || owner.disposed) return;
    owner.disposed = true;
    for (const child of Array.from(owner.children)) disposeOwner(child);
    owner.children.clear();
    for (const cleanup of owner.cleanups.splice(0).reverse()) {
        try { cleanup(); } catch (e) { console.error("Cleanup error:", e); }
    }
    if (owner.parent) owner.parent.children.delete(owner);
}


function isComponentRender() {
    return Boolean(currentComponentState && currentEffect === currentComponentState.renderComputation);
}

export function createRoot(fn) {
    const parent = currentOwner;
    const owner = createOwner(parent);
    const prevOwner = currentOwner;
    const prevEffect = currentEffect;
    currentOwner = owner;
    currentEffect = null;
    try {
        const registerCleanup = (cleanup) => {
            if (typeof cleanup !== "function") throw new TypeError("createRoot registerCleanup expects a function");
            if (owner.disposed) {
                try { cleanup(); } catch (error) { console.error("Cleanup error:", error); }
                return;
            }
            owner.cleanups.push(cleanup);
        };
        return fn(() => disposeOwner(owner), registerCleanup);
    } finally {
        currentOwner = prevOwner;
        currentEffect = prevEffect;
    }
}

export function signal(initial) {
    let componentSlot = -1;
    const componentRender = isComponentRender();
    if (componentRender) {
        componentSlot = currentComponentState.signalCursor++;
        const existing = currentComponentState.signals[componentSlot];
        if (existing) return existing;
    }
    let value = initial;
    const subscribers = new Set();
    const read = () => {
        if (currentEffect) {
            subscribers.add(currentEffect);
            currentEffect.dependencies.add(subscribers);
        }
        return value;
    };
    const writeValue = (nextVal) => {
        if (nextVal !== value) {
            value = nextVal;
            if (isBatching) {
                for (const sub of subscribers) batchedSubscribers.add(sub);
            } else {
                for (const sub of Array.from(subscribers)) sub.run();
            }
        }
        return value;
    };
    const write = (next) => {
        const nextVal = typeof next === "function" ? next(value) : next;
        return writeValue(nextVal);
    };
    read.set = write;
    read.setValue = writeValue;
    write.setValue = writeValue;
    const result = [read, write];
    if (currentComponentState && componentSlot >= 0) {
        currentComponentState.signals[componentSlot] = result;
    }
    __tyrus_signal_registry.add(read);
    const signalOwner = componentRender ? currentComponentState.owner : currentOwner;
    if (signalOwner && !signalOwner.disposed) {
        signalOwner.cleanups.push(() => __tyrus_signal_registry.delete(read));
    }
    return result;
}

function setOwnedDomHandler(target, eventName, handler, owner, boundary, suspense) {
    let events = __tyrus_dom_event_state.get(target);
    if (!events) {
        events = new Map();
        __tyrus_dom_event_state.set(target, events);
    }
    let record = events.get(eventName);
    if (!record) {
        record = { handler, owner, boundary, suspense, listener: null };
        record.listener = function (...args) {
            if (record.owner && record.owner.disposed) return;
            return runWithOwner(componentOwnerOf(record.owner), record.boundary, record.suspense, () => {
                try {
                    const result = record.handler.apply(this, args);
                    if (result && typeof result.then === "function") {
                        if (record.suspense) record.suspense.add(result);
                        Promise.resolve(result).catch((error) => {
                            if (record.boundary) record.boundary(error);
                            else console.error("Event handler error:", error);
                        });
                    }
                    return result;
                } catch (error) {
                    if (record.boundary) record.boundary(error);
                    else console.error("Event handler error:", error);
                }
            });
        };
        events.set(eventName, record);
        target.addEventListener(eventName, record.listener);
    } else {
        record.handler = handler;
        record.owner = owner;
        record.boundary = boundary;
        record.suspense = suspense;
    }
    const expected = record;
    registerOwnedCleanup(() => {
        if (events.get(eventName) !== expected) return;
        events.delete(eventName);
        target.removeEventListener(eventName, expected.listener);
        if (events.size === 0) __tyrus_dom_event_state.delete(target);
    }, owner);
}

function transferOwnedDomHandlers(source, target, owner) {
    const events = __tyrus_dom_event_state.get(source);
    if (!events) return;
    for (const [eventName, record] of events) {
        setOwnedDomHandler(target, eventName, record.handler, owner, record.boundary, record.suspense);
    }
}

function captureDomFocus(container) {
    const active = typeof document !== "undefined" ? document.activeElement : null;
    if (!active) return null;
    const path = [];
    let node = active;
    while (node && node !== container) {
        const parent = node.parentNode;
        if (!parent || !parent.childNodes) return null;
        const index = Array.prototype.indexOf.call(parent.childNodes, node);
        if (index < 0) return null;
        path.unshift(index);
        node = parent;
    }
    if (node !== container) return null;
    let selectionStart;
    let selectionEnd;
    let selectionDirection;
    try {
        selectionStart = active.selectionStart;
        selectionEnd = active.selectionEnd;
        selectionDirection = active.selectionDirection;
    } catch (_) {}
    return { path, selectionStart, selectionEnd, selectionDirection };
}

function restoreDomFocus(container, snapshot) {
    if (!snapshot) return;
    let target = container;
    for (const index of snapshot.path) target = target?.childNodes?.[index];
    if (!target || typeof target.focus !== "function") return;
    target.focus();
    if (Number.isInteger(snapshot.selectionStart) && Number.isInteger(snapshot.selectionEnd)
        && typeof target.setSelectionRange === "function") {
        try {
            target.setSelectionRange(snapshot.selectionStart, snapshot.selectionEnd, snapshot.selectionDirection || "none");
        } catch (_) {}
    }
}

function setDomClass(dom, value, isSvg) {
    const text = String(value ?? "");
    if (isSvg) dom.setAttribute("class", text);
    else dom.className = text;
}

function patchKeyedDomNode(previous, nextNode, owner) {
    if (!previous || !nextNode || previous.nodeType !== nextNode.nodeType) return nextNode;
    if (previous.nodeType === 3) {
        if (previous.nodeValue !== nextNode.nodeValue) previous.nodeValue = nextNode.nodeValue;
        return previous;
    }
    if (previous.nodeType !== 1 || previous.tagName !== nextNode.tagName
        || __tyrus_dom_unpatchable.has(previous) || __tyrus_dom_unpatchable.has(nextNode)) return nextNode;

    transferOwnedDomHandlers(nextNode, previous, owner);
    // The class of an SVG element is read only here; it travels with the
    // attributes below.
    if (typeof previous.className !== "object") previous.className = nextNode.className;
    if (previous.style && nextNode.style) {
        previous.style.cssText = nextNode.style.cssText;
        if (!nextNode.style.cssText) Object.assign(previous.style, nextNode.style);
    }
    for (const property of ["value", "checked", "disabled", "selected", "tabIndex"]) {
        if (property in nextNode) previous[property] = nextNode[property];
    }
    if (typeof previous.getAttributeNames === "function" && typeof nextNode.getAttributeNames === "function") {
        for (const name of previous.getAttributeNames()) {
            if (!nextNode.hasAttribute(name)) previous.removeAttribute(name);
        }
        for (const name of nextNode.getAttributeNames()) {
            previous.setAttribute(name, nextNode.getAttribute(name));
        }
    }
    const previousChildren = Array.from(previous.childNodes || []);
    const nextChildren = Array.from(nextNode.childNodes || []);
    const patchedChildren = nextChildren.map((child, index) => patchKeyedDomNode(previousChildren[index], child, owner));
    if (previousChildren.length !== patchedChildren.length
        || previousChildren.some((child, index) => child !== patchedChildren[index])) {
        previous.replaceChildren(...patchedChildren);
    }
    return previous;
}

function patchKeyedComponentDom(container, nextNode, owner) {
    const focus = captureDomFocus(container);
    const previous = container.firstChild;
    const patched = patchKeyedDomNode(previous, nextNode, owner);
    if (previous !== patched || container.childNodes.length !== 1) container.replaceChildren(patched);
    restoreDomFocus(container, focus);
}

function renderRetainedNestedComponent(vnode, namespace) {
    const context = currentNestedComponentContext;
    const index = context.cursor++;
    const previous = context.previous.get(index);
    let instance = previous;
    if (!instance || instance.tag !== vnode.tag) {
        if (instance) disposeOwner(instance.owner);
        const owner = createOwner(currentComponentState.owner);
        const parentOwner = currentOwner;
        const parentState = currentComponentState;
        currentOwner = owner;
        currentComponentState = null;
        const [version, bump] = signal(0);
        currentOwner = parentOwner;
        currentComponentState = parentState;
        instance = {
            tag: vnode.tag,
            owner,
            slot: slotElement("tyrus-component-slot", namespace),
            state: { signals: [], signalCursor: 0, signalCount: null, owner, hasRendered: false },
            props: vnode.props || {},
            childrenProps: vnode.children || [],
            children: new Map(),
            bump,
        };
        __tyrus_dom_unpatchable.add(instance.slot);
        const parentEffect = currentEffect;
        const previousNestedContext = currentNestedComponentContext;
        currentOwner = owner;
        try {
            effect(() => {
                version();
                const previousOutputOwner = currentOwner;
                const previousComponentState = currentComponentState;
                const previousEffect = currentEffect;
                const previousChildContext = currentNestedComponentContext;
                const nestedChildren = new Map();
                const nestedContext = { previous: instance.children, next: nestedChildren, cursor: 0 };
                const outputOwner = createOwner(currentOwner);
                outputOwner.component = instance.owner;
                instance.state.signalCursor = 0;
                instance.state.renderComputation = currentEffect;
                currentOwner = outputOwner;
                currentComponentState = instance.state;
                currentNestedComponentContext = nestedContext;
                let renderedSuccessfully = false;
                try {
                    const componentVNode = instance.tag(instance.props, instance.childrenProps);
                    if (instance.state.signalCount === null) {
                        instance.state.signalCount = instance.state.signalCursor;
                    } else if (instance.state.signalCursor !== instance.state.signalCount) {
                        throw new Error("A nested keyed component must call signal() in the same order on every render");
                    }
                    instance.state.hasRendered = true;
                    currentEffect = null;
                    const nextDom = render(componentVNode, namespace);
                    patchKeyedComponentDom(instance.slot, nextDom, outputOwner);
                    for (const [childIndex, child] of instance.children) {
                        if (!nestedChildren.has(childIndex)) disposeOwner(child.owner);
                    }
                    instance.children = nestedChildren;
                    renderedSuccessfully = true;
                } finally {
                    currentNestedComponentContext = previousChildContext;
                    currentComponentState = previousComponentState;
                    currentEffect = previousEffect;
                    currentOwner = previousOutputOwner;
                    if (!renderedSuccessfully) {
                        disposeOwner(outputOwner);
                        for (const [childIndex, child] of nestedChildren) {
                            if (instance.children.get(childIndex) !== child) disposeOwner(child.owner);
                        }
                    }
                }
            });
        } finally {
            currentNestedComponentContext = previousNestedContext;
            currentEffect = parentEffect;
            currentOwner = parentOwner;
            currentComponentState = parentState;
        }
    } else {
        instance.props = vnode.props || {};
        instance.childrenProps = vnode.children || [];
        instance.bump(value => value + 1);
    }
    context.next.set(index, instance);
    return instance.slot;
}

export function setSignalValue(setter, value) {
    if (typeof setter?.setValue === "function") setter.setValue(value);
    else setter(value);
}

export function computed(fn) {
    const [val, setVal] = signal(undefined);
    effect(() => {
        setVal(fn());
    });
    return val;
}

export function effect(fn) {
    const parent = currentOwner;
    const errorBoundary = currentErrorBoundary;
    const suspense = currentSuspense;
    const lifetime = createOwner(parent);
    const computation = { dependencies: new Set(), owner: null, run: null, disposed: false };
    const dispose = () => {
        if (computation.disposed) return;
        computation.disposed = true;
        for (const subscribers of computation.dependencies) subscribers.delete(computation);
        computation.dependencies.clear();
        disposeOwner(computation.owner);
    };
    lifetime.cleanups.push(dispose);
    const run = () => {
        if (computation.disposed) return;
        for (const subscribers of computation.dependencies) subscribers.delete(computation);
        computation.dependencies.clear();
        disposeOwner(computation.owner);
        computation.owner = createOwner(lifetime);
        const prevEffect = currentEffect;
        const prevOwner = currentOwner;
        currentEffect = computation;
        currentOwner = computation.owner;
        try {
            const cleanup = fn();
            if (cleanup && typeof cleanup.then === "function") {
                if (suspense) suspense.add(cleanup);
                Promise.resolve(cleanup).catch((err) => {
                    if (computation.disposed) return;
                    if (errorBoundary) {
                        errorBoundary(err);
                    } else {
                        console.error("Effect error:", err);
                    }
                });
            } else if (typeof cleanup === "function") {
                computation.owner.cleanups.push(cleanup);
            }
        } catch (err) {
            if (errorBoundary) {
                errorBoundary(err);
            } else {
                console.error("Effect error:", err);
            }
        } finally {
            currentEffect = prevEffect;
            currentOwner = prevOwner;
        }
    };
    computation.run = run;
    run();
    return dispose;
}

export function onMount(fn) {
    const componentRender = isComponentRender();
    if (componentRender && currentComponentState.hasRendered) return;
    const owner = componentRender ? currentComponentState.owner : currentOwner;
    const suspense = currentSuspense;
    if (typeof window !== "undefined") {
        queueMicrotask(async () => {
            if (!owner || owner.disposed) return;
            const prevOwner = currentOwner;
            currentOwner = owner;
            let result;
            try {
                result = fn();
            } catch (err) {
                console.error("onMount error:", err);
            } finally {
                currentOwner = prevOwner;
            }
            if (result && typeof result.then === "function" && suspense) suspense.add(result);
            try {
                const cleanup = await result;
                if (typeof cleanup === "function") {
                    if (owner.disposed) cleanup();
                    else owner.cleanups.push(cleanup);
                }
            } catch (err) {
                console.error("onMount error:", err);
            }
        });
    }
}

export function onCleanup(fn) {
    const componentRender = isComponentRender();
    if (componentRender && currentComponentState.hasRendered) return;
    const owner = componentRender ? currentComponentState.owner : currentOwner;
    if (typeof fn === "function" && owner && !owner.disposed) owner.cleanups.push(fn);
}

function registerOwnedCleanup(fn, owner = currentOwner) {
    owner = owner && !owner.disposed ? owner : null;
    let active = true;
    const dispose = () => {
        if (!active) return;
        active = false;
        if (owner) {
            const index = owner.cleanups.indexOf(dispose);
            if (index !== -1) owner.cleanups.splice(index, 1);
        }
        fn();
    };
    if (owner) owner.cleanups.push(dispose);
    return dispose;
}

function runWithOwner(owner, boundary, suspense, callback) {
    if (owner && owner.disposed) return;
    const prevOwner = currentOwner;
    const prevBoundary = currentErrorBoundary;
    const prevSuspense = currentSuspense;
    currentOwner = owner && !owner.disposed ? owner : null;
    currentErrorBoundary = boundary;
    currentSuspense = suspense;
    try {
        return callback();
    } finally {
        currentOwner = prevOwner;
        currentErrorBoundary = prevBoundary;
        currentSuspense = prevSuspense;
    }
}

function addOwnedEventListener(target, eventName, handler, options, owner = currentOwner, boundary = currentErrorBoundary, suspense = currentSuspense) {
    const listener = function (...args) {
        return runWithOwner(owner, boundary, suspense, () => handler.apply(this, args));
    };
    target.addEventListener(eventName, listener, options);
    return registerOwnedCleanup(() => target.removeEventListener(eventName, listener, options), owner);
}

function registerOwnedTimer(kind, id) {
    if (!currentOwner || currentOwner.disposed) return id;
    const key = `${kind}:${String(id)}`;
    let record;
    const cleanup = () => {
        if (__tyrus_owned_timers.get(key) !== record) return;
        __tyrus_owned_timers.delete(key);
        if (typeof window !== "undefined") {
            if (kind === "interval") window.clearInterval(id);
            else if (kind === "animation") window.cancelAnimationFrame(id);
            else if (kind === "idle" && typeof window.cancelIdleCallback === "function") window.cancelIdleCallback(id);
            else window.clearTimeout(id);
        }
    };
    record = { owner: currentOwner, cleanup };
    __tyrus_owned_timers.set(key, record);
    currentOwner.cleanups.push(cleanup);
    return id;
}

function releaseOwnedTimer(kind, id) {
    const key = `${kind}:${String(id)}`;
    const record = __tyrus_owned_timers.get(key);
    if (record) {
        __tyrus_owned_timers.delete(key);
        const index = record.owner.cleanups.indexOf(record.cleanup);
        if (index !== -1) record.owner.cleanups.splice(index, 1);
    }
}

function clearOwnedTimer(kind, id) {
    releaseOwnedTimer(kind, id);
    if (typeof window !== "undefined") {
        if (kind === "interval") window.clearInterval(id);
        else if (kind === "animation") window.cancelAnimationFrame(id);
        else if (kind === "idle" && typeof window.cancelIdleCallback === "function") window.cancelIdleCallback(id);
        else window.clearTimeout(id);
    }
}

export function setInterval(fn, ms) {
    if (typeof window !== "undefined") {
        const id = window.setInterval(fn, ms);
        return registerOwnedTimer("interval", id);
    }
    return 0;
}

export function clearInterval(id) {
    clearOwnedTimer("interval", id);
}

export function setTimeout(fn, ms) {
    if (typeof window !== "undefined") {
        const id = window.setTimeout(() => {
            releaseOwnedTimer("timeout", id);
            fn();
        }, ms);
        return registerOwnedTimer("timeout", id);
    }
    return 0;
}

export function clearTimeout(id) {
    clearOwnedTimer("timeout", id);
}

export function setTitle(title) {
    if (typeof document !== "undefined") {
        try { document.title = String(title); } catch (_) {}
    }
}

export function Show(props, children) {
    return {
        tag: Show,
        props: props || {},
        children: children || [],
        __isVNode: true,
        __isShow: true,
    };
}

export function getStorageItem(key) {
    try {
        return typeof window !== "undefined" ? window.localStorage.getItem(key) : null;
    } catch (e) {
        return null;
    }
}

export function setStorageItem(key, value) {
    try {
        if (typeof window !== "undefined") {
            window.localStorage.setItem(key, value);
        }
    } catch (e) {}
}

export function removeStorageItem(key) {
    try {
        if (typeof window !== "undefined") {
            window.localStorage.removeItem(key);
        }
    } catch (e) {}
}

export function clearStorage() {
    try {
        if (typeof window !== "undefined") {
            window.localStorage.clear();
        }
    } catch (e) {}
}

export function getSessionItem(key) {
    try {
        return typeof window !== "undefined" ? window.sessionStorage.getItem(key) : null;
    } catch (e) {
        return null;
    }
}

export function setSessionItem(key, value) {
    try {
        if (typeof window !== "undefined") {
            window.sessionStorage.setItem(key, value);
        }
    } catch (e) {}
}

export function removeSessionItem(key) {
    try {
        if (typeof window !== "undefined") {
            window.sessionStorage.removeItem(key);
        }
    } catch (e) {}
}

export function clearSession() {
    try {
        if (typeof window !== "undefined") {
            window.sessionStorage.clear();
        }
    } catch (e) {}
}

export function setMeta(name, content) {
    if (typeof document === "undefined") return;
    try {
        let meta = document.querySelector(`meta[name="${name}"]`);
        if (!meta) {
            meta = document.createElement("meta");
            meta.setAttribute("name", name);
            document.head.appendChild(meta);
        }
        meta.setAttribute("content", content);
    } catch (_) {
    }
}

export function getCookie(name) {
    if (typeof document === "undefined") return null;
    const prefix = encodeURIComponent(String(name ?? "")) + "=";
    const parts = document.cookie.split(";");
    for (let i = 0; i < parts.length; i++) {
        let part = parts[i].trim();
        if (part.indexOf(prefix) === 0) {
            try {
                return decodeURIComponent(part.substring(prefix.length));
            } catch (_) {
                return null;
            }
        }
    }
    return null;
}

export function setCookie(name, value) {
    if (typeof document === "undefined") return;
    document.cookie = `${encodeURIComponent(name)}=${encodeURIComponent(value)}; path=/; SameSite=Lax`;
}

export function removeCookie(name) {
    if (typeof document === "undefined") return;
    document.cookie = `${encodeURIComponent(name)}=; path=/; expires=Thu, 01 Jan 1970 00:00:00 GMT`;
}

export async function clipboardWriteText(text) {
    const result = await copyToClipboard(text);
    return result.tag === 0 ? __tyrusWebOk() : result;
}

export async function clipboardReadText() {
    return readFromClipboard();
}

export function requestAnimationFrame(fn) {
    if (typeof window !== "undefined") {
        let id;
        id = window.requestAnimationFrame((time) => {
            releaseOwnedTimer("animation", id);
            fn(time);
        });
        return registerOwnedTimer("animation", id);
    }
    return 0;
}

export function cancelAnimationFrame(id) {
    clearOwnedTimer("animation", id);
}

export function performanceNow() {
    if (typeof performance !== "undefined") {
        return performance.now();
    }
    return 0;
}

export function scrollTo(x, y) {
    if (typeof window !== "undefined") {
        window.scrollTo(x, y);
    }
}

export function scrollBy(dx, dy) {
    if (typeof window !== "undefined") {
        window.scrollBy(dx, dy);
    }
}

export function isOnline() {
    if (typeof navigator !== "undefined") {
        return Boolean(navigator.onLine);
    }
    return false;
}

export function vibrate(durationMs) {
    if (typeof navigator !== "undefined" && typeof navigator.vibrate === "function") {
        return navigator.vibrate(durationMs);
    }
    return false;
}

export function prefersColorScheme() {
    if (typeof window !== "undefined" && typeof window.matchMedia === "function") {
        return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
    }
    return "light";
}

export function prefersReducedMotion() {
    if (typeof window !== "undefined" && typeof window.matchMedia === "function") {
        return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    }
    return false;
}

export function setCssVariable(name, value) {
    if (typeof document !== "undefined" && document.documentElement) {
        const prop = name.startsWith("--") ? name : "--" + name;
        document.documentElement.style.setProperty(prop, String(value));
    }
}

export function getCssVariable(name) {
    if (typeof window !== "undefined" && typeof document !== "undefined" && document.documentElement) {
        const prop = name.startsWith("--") ? name : "--" + name;
        return window.getComputedStyle(document.documentElement).getPropertyValue(prop).trim();
    }
    return "";
}

export function requestFullscreen() {
    if (typeof document === "undefined" || !document.documentElement || typeof document.documentElement.requestFullscreen !== "function") {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_FULLSCREEN_UNSUPPORTED", message: "The Fullscreen API is not supported by this browser." }));
    }
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_FULLSCREEN_SECURE_CONTEXT", message: "Fullscreen mode requires a secure browser context." }));
    }
    try {
        return Promise.resolve(document.documentElement.requestFullscreen()).then(
            () => __tyrusWebOk(undefined),
            (error) => __tyrusWebErr({ code: __tyrusWebErrorCode(error, "ERR_WEB_FULLSCREEN_REQUEST_FAILED", "ERR_WEB_FULLSCREEN_ABORTED"), message: __tyrusWebErrorMessage(error) })
        );
    } catch (error) {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_FULLSCREEN_REQUEST_FAILED", message: __tyrusWebErrorMessage(error) }));
    }
}

export function exitFullscreen() {
    if (typeof document === "undefined" || typeof document.exitFullscreen !== "function") {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_FULLSCREEN_UNSUPPORTED", message: "The Fullscreen API is not supported by this browser." }));
    }
    if (!document.fullscreenElement) return Promise.resolve(__tyrusWebOk(undefined));
    try {
        return Promise.resolve(document.exitFullscreen()).then(
            () => __tyrusWebOk(undefined),
            (error) => __tyrusWebErr({ code: "ERR_WEB_FULLSCREEN_EXIT_FAILED", message: __tyrusWebErrorMessage(error) })
        );
    } catch (error) {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_FULLSCREEN_EXIT_FAILED", message: __tyrusWebErrorMessage(error) }));
    }
}

export function isFullscreen() {
    if (typeof document !== "undefined") {
        return Boolean(document.fullscreenElement);
    }
    return false;
}

export function requestIdleCallback(fn) {
    if (typeof window !== "undefined" && typeof window.requestIdleCallback === "function") {
        let id;
        id = window.requestIdleCallback((deadline) => {
            releaseOwnedTimer("idle", id);
            fn(deadline);
        });
        return registerOwnedTimer("idle", id);
    }
    return setTimeout(fn, 1);
}

export function cancelIdleCallback(id) {
    if (typeof window !== "undefined" && typeof window.requestIdleCallback === "function" && typeof window.cancelIdleCallback === "function") {
        clearOwnedTimer("idle", id);
    } else {
        clearTimeout(id);
    }
}

export function speak(text) {
    if (typeof window !== "undefined" && "speechSynthesis" in window) {
        const utterance = new SpeechSynthesisUtterance(String(text));
        window.speechSynthesis.speak(utterance);
    }
}

export function cancelSpeech() {
    if (typeof window !== "undefined" && "speechSynthesis" in window) {
        window.speechSynthesis.cancel();
    }
}

export function share(title, text, url) {
    if (typeof navigator === "undefined" || typeof navigator.share !== "function") {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_SHARE_UNSUPPORTED", message: "The Web Share API is not supported by this browser." }));
    }
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_SHARE_SECURE_CONTEXT", message: "Web Share requires a secure browser context." }));
    }
    try {
        return Promise.resolve(navigator.share({
            title: title || undefined,
            text: text || undefined,
            url: url || undefined,
        })).then(
            () => __tyrusWebOk(undefined),
            (error) => {
                const errorName = __tyrusWebErrorName(error);
                const code = errorName === "AbortError" ? "ERR_WEB_SHARE_ABORTED"
                    : errorName === "NotAllowedError" ? "ERR_WEB_SHARE_PERMISSION_DENIED" : "ERR_WEB_SHARE_FAILED";
                return __tyrusWebErr({ code, message: __tyrusWebErrorMessage(error) });
            }
        );
    } catch (error) {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_SHARE_FAILED", message: __tyrusWebErrorMessage(error) }));
    }
}

export function canShare() {
    if (typeof navigator !== "undefined" && typeof navigator.canShare === "function") {
        return navigator.canShare({ text: "test" });
    }
    return false;
}

export async function requestNotificationPermission() {
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return __tyrusWebErr({ code: "ERR_WEB_NOTIFICATION_SECURE_CONTEXT", message: "Notification permission requires a secure browser context." });
    }
    if (typeof Notification === "undefined" || typeof Notification.requestPermission !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_NOTIFICATION_UNSUPPORTED", message: "System notifications are not supported by this browser." });
    }
    try {
        return __tyrusWebOk(await Notification.requestPermission());
    } catch (error) {
        let name = "";
        try {
            name = error && typeof error.name === "string" ? error.name : "";
        } catch (_) {}
        if (name === "SecurityError") {
            return __tyrusWebErr({ code: "ERR_WEB_NOTIFICATION_SECURE_CONTEXT", message: "Notification permission was blocked by the browser security context or policy." });
        }
        if (name === "NotAllowedError") {
            return __tyrusWebErr({ code: "ERR_WEB_NOTIFICATION_PERMISSION_DENIED", message: "The browser denied the notification permission request." });
        }
        return __tyrusWebErr({ code: "ERR_WEB_NOTIFICATION_REQUEST_FAILED", message: "The notification permission request failed." });
    }
}

export function showNotification(title, body) {
    if (typeof Notification !== "undefined" && Notification.permission === "granted") {
        new Notification(String(title), { body: body || undefined });
    }
}

export function setAppBadge(count) {
    if (typeof navigator === "undefined" || typeof navigator.setAppBadge !== "function") {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_BADGE_UNSUPPORTED", message: "The App Badge API is not supported by this browser." }));
    }
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_BADGE_SECURE_CONTEXT", message: "App badges require a secure browser context." }));
    }
    try {
        return Promise.resolve(navigator.setAppBadge(count)).then(
            () => __tyrusWebOk(undefined),
            (error) => __tyrusWebErr({ code: "ERR_WEB_BADGE_SET_FAILED", message: __tyrusWebErrorMessage(error) })
        );
    } catch (error) {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_BADGE_SET_FAILED", message: __tyrusWebErrorMessage(error) }));
    }
}

export function clearAppBadge() {
    if (typeof navigator === "undefined" || typeof navigator.clearAppBadge !== "function") {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_BADGE_UNSUPPORTED", message: "The App Badge API is not supported by this browser." }));
    }
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_BADGE_SECURE_CONTEXT", message: "App badges require a secure browser context." }));
    }
    try {
        return Promise.resolve(navigator.clearAppBadge()).then(
            () => __tyrusWebOk(undefined),
            (error) => __tyrusWebErr({ code: "ERR_WEB_BADGE_CLEAR_FAILED", message: __tyrusWebErrorMessage(error) })
        );
    } catch (error) {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_BADGE_CLEAR_FAILED", message: __tyrusWebErrorMessage(error) }));
    }
}

export function windowWidth() {
    if (typeof window !== "undefined") {
        return window.innerWidth | 0;
    }
    return 0;
}

export function windowHeight() {
    if (typeof window !== "undefined") {
        return window.innerHeight | 0;
    }
    return 0;
}

export function windowScrollX() {
    if (typeof window !== "undefined") {
        return (window.scrollX || window.pageXOffset || 0) | 0;
    }
    return 0;
}

export function windowScrollY() {
    if (typeof window !== "undefined") {
        return (window.scrollY || window.pageYOffset || 0) | 0;
    }
    return 0;
}

export function getCurrentPosition() {
    if (typeof navigator === "undefined" || !navigator.geolocation) {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_GEOLOCATION_UNSUPPORTED", message: "Geolocation is not supported by this browser." }));
    }
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_GEOLOCATION_SECURE_CONTEXT", message: "Geolocation requires a secure browser context." }));
    }
    return new Promise((resolve) => {
        try {
            navigator.geolocation.getCurrentPosition(
                (pos) => resolve(__tyrusWebOk({
                    latitude: pos.coords.latitude,
                    longitude: pos.coords.longitude,
                    accuracy: pos.coords.accuracy,
                })),
                (err) => {
                    const code = err && err.code === 1 ? "ERR_WEB_GEOLOCATION_PERMISSION_DENIED"
                        : err && err.code === 3 ? "ERR_WEB_GEOLOCATION_TIMEOUT" : "ERR_WEB_GEOLOCATION_FAILED";
                    resolve(__tyrusWebErr({ code, message: __tyrusWebErrorMessage(err && err.message || "Geolocation error") }));
                }
            );
        } catch (error) {
            resolve(__tyrusWebErr({ code: "ERR_WEB_GEOLOCATION_FAILED", message: __tyrusWebErrorMessage(error) }));
        }
    });
}

export function getBattery() {
    if (typeof navigator === "undefined" || typeof navigator.getBattery !== "function") {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_BATTERY_UNSUPPORTED", message: "The Battery Status API is not supported by this browser." }));
    }
    return Promise.resolve().then(() => navigator.getBattery()).then((b) => __tyrusWebOk({
            level: b.level,
            charging: b.charging,
            chargingTime: b.chargingTime,
        })).catch((error) => __tyrusWebErr({ code: "ERR_WEB_BATTERY_READ_FAILED", message: __tyrusWebErrorMessage(error) }));
}

let __tyrus_wake_lock_sentinel = null;

export async function requestWakeLock() {
    if (typeof navigator === "undefined" || !navigator.wakeLock || typeof navigator.wakeLock.request !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_WAKE_LOCK_UNSUPPORTED", message: "The Screen Wake Lock API is not supported by this browser." });
    }
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return __tyrusWebErr({ code: "ERR_WEB_WAKE_LOCK_SECURE_CONTEXT", message: "Screen wake locks require a secure browser context." });
    }
    try {
        __tyrus_wake_lock_sentinel = await navigator.wakeLock.request("screen");
        return __tyrusWebOk(true);
    } catch (error) {
        return __tyrusWebErr({ code: __tyrusWebErrorCode(error, "ERR_WEB_WAKE_LOCK_REQUEST_FAILED", "ERR_WEB_WAKE_LOCK_ABORTED"), message: __tyrusWebErrorMessage(error) });
    }
}

export async function releaseWakeLock() {
    if (!__tyrus_wake_lock_sentinel) return __tyrusWebOk(undefined);
    const sentinel = __tyrus_wake_lock_sentinel;
    try {
        await sentinel.release();
        __tyrus_wake_lock_sentinel = null;
        return __tyrusWebOk(undefined);
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_WAKE_LOCK_RELEASE_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

const __tyrus_broadcast_channels = new Map();

function __get_or_create_broadcast(channel) {
    if (!__tyrus_broadcast_channels.has(channel)) {
        if (typeof BroadcastChannel !== "undefined") {
            __tyrus_broadcast_channels.set(channel, new BroadcastChannel(channel));
        } else {
            __tyrus_broadcast_channels.set(channel, null);
        }
    }
    return __tyrus_broadcast_channels.get(channel);
}

export function broadcastPost(channel, message) {
    const bc = __get_or_create_broadcast(channel);
    if (bc) {
        bc.postMessage(String(message));
    }
}

export function broadcastSubscribe(channel, handler) {
    const bc = __get_or_create_broadcast(channel);
    if (bc && typeof handler === "function") {
        const owner = currentOwner;
        const boundary = currentErrorBoundary;
        const suspense = currentSuspense;
        let active = true;
        const listener = (event) => {
            if (active) runWithOwner(owner, boundary, suspense, () => handler(event.data));
        };
        bc.addEventListener("message", listener);
        return registerOwnedCleanup(() => {
            active = false;
            bc.removeEventListener("message", listener);
        }, owner);
    }
    return () => {};
}

export async function registerServiceWorker(scriptUrl) {
    if (typeof navigator === "undefined" || !navigator.serviceWorker || typeof navigator.serviceWorker.register !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_SERVICE_WORKER_UNSUPPORTED", message: "Service Workers are not supported by this browser." });
    }
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return __tyrusWebErr({ code: "ERR_WEB_SERVICE_WORKER_SECURE_CONTEXT", message: "Service Workers require a secure browser context." });
    }
    try {
        await navigator.serviceWorker.register(scriptUrl);
        return __tyrusWebOk(undefined);
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_SERVICE_WORKER_REGISTER_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export async function unregisterServiceWorker() {
    if (typeof navigator === "undefined" || !navigator.serviceWorker || typeof navigator.serviceWorker.getRegistration !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_SERVICE_WORKER_UNSUPPORTED", message: "Service Workers are not supported by this browser." });
    }
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return __tyrusWebErr({ code: "ERR_WEB_SERVICE_WORKER_SECURE_CONTEXT", message: "Service Workers require a secure browser context." });
    }
    try {
        const reg = await navigator.serviceWorker.getRegistration();
        return __tyrusWebOk(reg ? await reg.unregister() : false);
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_SERVICE_WORKER_UNREGISTER_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export function announce(message) {
    if (typeof document === "undefined") return;
    let liveRegion = document.getElementById("__tyrus_live_region");
    if (!liveRegion) {
        liveRegion = document.createElement("div");
        liveRegion.id = "__tyrus_live_region";
        liveRegion.setAttribute("aria-live", "polite");
        liveRegion.setAttribute("aria-atomic", "true");
        liveRegion.style.position = "absolute";
        liveRegion.style.width = "1px";
        liveRegion.style.height = "1px";
        liveRegion.style.padding = "0";
        liveRegion.style.overflow = "hidden";
        liveRegion.style.clip = "rect(0, 0, 0, 0)";
        liveRegion.style.whiteSpace = "nowrap";
        liveRegion.style.border = "0";
        document.body.appendChild(liveRegion);
    }
    liveRegion.textContent = String(message);
}

export function createIntersectionObserver(targetSelector, callback) {
    if (typeof window === "undefined" || !("IntersectionObserver" in window)) {
        return () => {};
    }
    const el = typeof targetSelector === "string" ? document.querySelector(targetSelector) : targetSelector;
    if (!el) return () => {};
    const owner = currentOwner;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    let active = true;
    const observer = new IntersectionObserver((entries) => {
        if (active) runWithOwner(owner, boundary, suspense, () => {
            if (entries.length > 0 && typeof callback === "function") callback(entries[0].isIntersecting);
        });
    });
    observer.observe(el);
    return registerOwnedCleanup(() => {
        active = false;
        observer.disconnect();
    }, owner);
}

export function createResizeObserver(targetSelector, callback) {
    if (typeof window === "undefined" || !("ResizeObserver" in window)) {
        return () => {};
    }
    const el = typeof targetSelector === "string" ? document.querySelector(targetSelector) : targetSelector;
    if (!el) return () => {};
    const owner = currentOwner;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    let active = true;
    const observer = new ResizeObserver((entries) => {
        if (active) runWithOwner(owner, boundary, suspense, () => {
            if (entries.length > 0 && typeof callback === "function") {
                const cr = entries[0].contentRect;
                callback(Math.round(cr.width), Math.round(cr.height));
            }
        });
    });
    observer.observe(el);
    return registerOwnedCleanup(() => {
        active = false;
        observer.disconnect();
    }, owner);
}

export function getScreenInfo() {
    if (typeof window !== "undefined" && window.screen) {
        return {
            width: window.screen.width | 0,
            height: window.screen.height | 0,
            availWidth: window.screen.availWidth | 0,
            availHeight: window.screen.availHeight | 0,
            colorDepth: window.screen.colorDepth | 0,
        };
    }
    return { width: 0, height: 0, availWidth: 0, availHeight: 0, colorDepth: 0 };
}

export function getNetworkInfo() {
    if (typeof navigator !== "undefined" && navigator.connection) {
        const c = navigator.connection;
        return {
            effectiveType: String(c.effectiveType || "4g"),
            downlink: Number(c.downlink || 10.0),
            rtt: (c.rtt || 50) | 0,
            saveData: Boolean(c.saveData),
        };
    }
    return { effectiveType: "unknown", downlink: 0.0, rtt: 0, saveData: false };
}

export function getUserAgent() {
    return typeof navigator !== "undefined" ? String(navigator.userAgent || "") : "";
}

export function getLanguage() {
    return typeof navigator !== "undefined" ? String(navigator.language || "") : "";
}

export function isDocumentVisible() {
    return typeof document !== "undefined" && document.visibilityState === "visible";
}

export function isDocumentFocused() {
    return typeof document !== "undefined" && typeof document.hasFocus === "function" && document.hasFocus();
}

export function historyBack() {
    if (typeof window !== "undefined" && window.history) {
        window.history.back();
    }
}

export function historyForward() {
    if (typeof window !== "undefined" && window.history) {
        window.history.forward();
    }
}

export function historyGo(delta) {
    if (typeof window !== "undefined" && window.history) {
        window.history.go(delta | 0);
    }
}

export function reloadPage() {
    if (typeof window !== "undefined" && window.location) {
        window.location.reload();
    }
}

export function focus(selector) {
    if (typeof document === "undefined") return;
    const el = document.querySelector(selector);
    if (el && typeof el.focus === "function") {
        el.focus();
    }
}

export function blur(selector) {
    if (typeof document === "undefined") return;
    const el = document.querySelector(selector);
    if (el && typeof el.blur === "function") {
        el.blur();
    }
}

export function downloadFile(filename, content, mimeType) {
    if (typeof document === "undefined") return;
    const blob = new Blob([content], { type: mimeType || "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
}

export function printPage() {
    if (typeof window !== "undefined" && typeof window.print === "function") {
        window.print();
    }
}

let __tyrus_audio_ctx = null;
let __tyrus_active_audio_oscillators = new Set();
let __tyrus_active_audio_elements = new Set();
let __tyrus_audio_element_disposers = new WeakMap();

function __tyrus_track_audio_oscillator(oscillator) {
    __tyrus_active_audio_oscillators.add(oscillator);
    oscillator.onended = () => __tyrus_active_audio_oscillators.delete(oscillator);
}

export function beep(freq, durationMs) {
    if (typeof window === "undefined") return;
    try {
        const AudioCtx = window.AudioContext || window.webkitAudioContext;
        if (!AudioCtx) return;
        if (!__tyrus_audio_ctx || __tyrus_audio_ctx.state === "closed") {
            __tyrus_audio_ctx = new AudioCtx();
            __tyrus_analyser = null;
        }
        if (__tyrus_audio_ctx.state === "suspended") {
            __tyrus_audio_ctx.resume().catch(() => {});
        }
        const osc = __tyrus_audio_ctx.createOscillator();
        __tyrus_track_audio_oscillator(osc);
        const gain = __tyrus_audio_ctx.createGain();
        osc.connect(gain);
        gain.connect(__tyrus_audio_ctx.destination);
        osc.frequency.value = freq > 0 ? freq : 440;
        gain.gain.setValueAtTime(0.1, __tyrus_audio_ctx.currentTime);
        const dur = (durationMs > 0 ? durationMs : 200) / 1000;
        gain.gain.exponentialRampToValueAtTime(0.0001, __tyrus_audio_ctx.currentTime + dur);
        osc.start();
        osc.stop(__tyrus_audio_ctx.currentTime + dur);
    } catch (e) {}
}

export function onShortcut(keyCombo, handler) {
    if (typeof window === "undefined" || typeof handler !== "function") {
        return () => {};
    }
    const parts = String(keyCombo).toLowerCase().split("+").map(s => s.trim());
    const listener = (event) => {
        const ctrlNeeded = parts.includes("ctrl") || parts.includes("control");
        const altNeeded = parts.includes("alt");
        const shiftNeeded = parts.includes("shift");
        const metaNeeded = parts.includes("meta") || parts.includes("cmd");
        if (ctrlNeeded && !event.ctrlKey) return;
        if (altNeeded && !event.altKey) return;
        if (shiftNeeded && !event.shiftKey) return;
        if (metaNeeded && !event.metaKey) return;
        const mainKey = parts.filter(p => !["ctrl", "control", "alt", "shift", "meta", "cmd"].includes(p))[0];
        if (mainKey && event.key.toLowerCase() === mainKey) {
            event.preventDefault();
            handler();
        }
    };
    window.addEventListener("keydown", listener);
    return registerOwnedCleanup(() => window.removeEventListener("keydown", listener));
}

const __TYRUS_IDB_NAME = "tyrus_storage_db";
const __TYRUS_IDB_STORE = "keyval";

function __open_tyrus_idb() {
    return new Promise((resolve, reject) => {
        if (typeof window === "undefined" || !window.indexedDB) {
            return reject({ code: "ERR_WEB_INDEXEDDB_UNSUPPORTED", message: "IndexedDB is not supported by this browser." });
        }
        const req = window.indexedDB.open(__TYRUS_IDB_NAME, 1);
        req.onupgradeneeded = () => {
            const db = req.result;
            if (!db.objectStoreNames.contains(__TYRUS_IDB_STORE)) {
                db.createObjectStore(__TYRUS_IDB_STORE);
            }
        };
        req.onsuccess = () => resolve(req.result);
        req.onerror = () => reject(req.error);
    });
}

function __watch_tyrus_idb_transaction(db, transaction, fallback, readResult) {
    return new Promise((resolve) => {
        let settled = false;
        const finish = (failed) => {
            if (settled) return;
            settled = true;
            try { db.close(); } catch (_) {}
            resolve(failed
                ? __tyrusWebErr({ code: "ERR_WEB_INDEXEDDB_TRANSACTION_FAILED", message: "The IndexedDB transaction failed or was aborted." })
                : __tyrusWebOk(readResult()));
        };
        transaction.oncomplete = () => finish(false);
        transaction.onerror = () => finish(true);
        transaction.onabort = () => finish(true);
    });
}

export async function idbSet(key, value) {
    try {
        const db = await __open_tyrus_idb();
        const tx = db.transaction(__TYRUS_IDB_STORE, "readwrite");
        tx.objectStore(__TYRUS_IDB_STORE).put(String(value), String(key));
        return __watch_tyrus_idb_transaction(db, tx, false, () => true);
    } catch (error) {
        return __tyrusWebErr(error && error.code ? error : { code: "ERR_WEB_INDEXEDDB_OPEN_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export async function idbGet(key) {
    try {
        const db = await __open_tyrus_idb();
        const tx = db.transaction(__TYRUS_IDB_STORE, "readonly");
        const req = tx.objectStore(__TYRUS_IDB_STORE).get(String(key));
        let value = "";
        req.onsuccess = () => { value = req.result !== undefined ? String(req.result) : ""; };
        return __watch_tyrus_idb_transaction(db, tx, "", () => value);
    } catch (error) {
        return __tyrusWebErr(error && error.code ? error : { code: "ERR_WEB_INDEXEDDB_OPEN_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export async function idbDelete(key) {
    try {
        const db = await __open_tyrus_idb();
        const tx = db.transaction(__TYRUS_IDB_STORE, "readwrite");
        tx.objectStore(__TYRUS_IDB_STORE).delete(String(key));
        return __watch_tyrus_idb_transaction(db, tx, false, () => true);
    } catch (error) {
        return __tyrusWebErr(error && error.code ? error : { code: "ERR_WEB_INDEXEDDB_OPEN_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export async function idbClear() {
    try {
        const db = await __open_tyrus_idb();
        const tx = db.transaction(__TYRUS_IDB_STORE, "readwrite");
        tx.objectStore(__TYRUS_IDB_STORE).clear();
        return __watch_tyrus_idb_transaction(db, tx, false, () => true);
    } catch (error) {
        return __tyrusWebErr(error && error.code ? error : { code: "ERR_WEB_INDEXEDDB_OPEN_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

const __tyrus_owned_position_watches = new Map();

export function watchPosition(callback) {
    if (typeof navigator !== "undefined" && navigator.geolocation) {
        const owner = currentOwner;
        const boundary = currentErrorBoundary;
        const suspense = currentSuspense;
        const record = { active: true, id: 0, dispose: null };
        const id = navigator.geolocation.watchPosition(
            (pos) => {
                if (record.active && typeof callback === "function") {
                    runWithOwner(owner, boundary, suspense, () => callback({
                        latitude: pos.coords.latitude,
                        longitude: pos.coords.longitude,
                        accuracy: pos.coords.accuracy,
                    }));
                }
            },
            () => {},
            { enableHighAccuracy: true }
        );
        record.id = id | 0;
        record.dispose = registerOwnedCleanup(() => {
            if (!record.active) return;
            record.active = false;
            __tyrus_owned_position_watches.delete(record.id);
            navigator.geolocation.clearWatch(id);
        });
        __tyrus_owned_position_watches.set(record.id, record);
        return record.id;
    }
    return 0;
}

export function clearWatch(id) {
    const watchId = id | 0;
    const record = __tyrus_owned_position_watches.get(watchId);
    if (record && typeof record.dispose === "function") {
        record.dispose();
    } else if (typeof navigator !== "undefined" && navigator.geolocation) {
        navigator.geolocation.clearWatch(watchId);
    }
}

export function createWebSocket(url, onMessage) {
    if (typeof WebSocket === "undefined") {
        return () => {};
    }
    try {
        const owner = currentOwner;
        const boundary = currentErrorBoundary;
        const suspense = currentSuspense;
        const ws = new WebSocket(url);
        if (typeof onMessage === "function") {
            ws.onmessage = (event) => runWithOwner(owner, boundary, suspense, () => onMessage(String(event.data)));
        }
        registerOwnedCleanup(() => ws.close(), owner);
        return (data) => {
            if (ws.readyState === WebSocket.OPEN) {
                ws.send(String(data));
            }
        };
    } catch (e) {
        return () => {};
    }
}

export function createEventSource(url, onMessage) {
    if (typeof EventSource === "undefined") {
        return () => {};
    }
    try {
        const owner = currentOwner;
        const boundary = currentErrorBoundary;
        const suspense = currentSuspense;
        const es = new EventSource(url);
        if (typeof onMessage === "function") {
            es.onmessage = (event) => runWithOwner(owner, boundary, suspense, () => onMessage(String(event.data)));
        }
        return registerOwnedCleanup(() => es.close(), owner);
    } catch (e) {
        return () => {};
    }
}

export function createWorker(scriptUrl, onMessage) {
    if (typeof Worker === "undefined") {
        return () => {};
    }
    try {
        const owner = currentOwner;
        const boundary = currentErrorBoundary;
        const suspense = currentSuspense;
        const worker = new Worker(scriptUrl);
        if (typeof onMessage === "function") {
            worker.onmessage = (event) => runWithOwner(owner, boundary, suspense, () => onMessage(String(event.data)));
        }
        let active = true;
        registerOwnedCleanup(() => {
            active = false;
            worker.terminate();
        }, owner);
        return (msg) => {
            if (active) worker.postMessage(msg);
        };
    } catch (e) {
        return () => {};
    }
}

export function createMutationObserver(selector, callback) {
    if (typeof MutationObserver === "undefined" || typeof document === "undefined") {
        return () => {};
    }
    const target = typeof selector === "string" ? document.querySelector(selector) : selector;
    if (!target) return () => {};
    const owner = currentOwner;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    let active = true;
    const observer = new MutationObserver(() => {
        if (active) runWithOwner(owner, boundary, suspense, () => {
            if (typeof callback === "function") callback();
        });
    });
    observer.observe(target, { attributes: true, childList: true, subtree: true });
    return registerOwnedCleanup(() => {
        active = false;
        observer.disconnect();
    }, owner);
}

export async function getUserMedia(video, audio) {
    if (typeof navigator === "undefined" || !navigator.mediaDevices || typeof navigator.mediaDevices.getUserMedia !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_MEDIA_UNSUPPORTED", message: "Camera and microphone capture are not supported by this browser." });
    }
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return __tyrusWebErr({ code: "ERR_WEB_MEDIA_SECURE_CONTEXT", message: "Camera and microphone capture require a secure browser context." });
    }
    try {
        const stream = await navigator.mediaDevices.getUserMedia({ video: Boolean(video), audio: Boolean(audio) });
        if (stream && typeof stream.getTracks === "function") {
            for (const track of stream.getTracks()) {
                try { track.stop(); } catch (e) {}
            }
        }
        return __tyrusWebOk(Boolean(stream));
    } catch (error) {
        const name = __tyrusWebErrorName(error);
        const code = name === "AbortError" ? "ERR_WEB_MEDIA_ABORTED"
            : name === "NotAllowedError" || name === "SecurityError" ? "ERR_WEB_MEDIA_PERMISSION_DENIED"
                : "ERR_WEB_MEDIA_REQUEST_FAILED";
        return __tyrusWebErr({ code, message: __tyrusWebErrorMessage(error) });
    }
}

export async function getDisplayMedia() {
    if (typeof navigator === "undefined" || !navigator.mediaDevices || typeof navigator.mediaDevices.getDisplayMedia !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_DISPLAY_CAPTURE_UNSUPPORTED", message: "Display capture is not supported by this browser." });
    }
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return __tyrusWebErr({ code: "ERR_WEB_DISPLAY_CAPTURE_SECURE_CONTEXT", message: "Display capture requires a secure browser context." });
    }
    try {
        const stream = await navigator.mediaDevices.getDisplayMedia();
        if (stream && typeof stream.getTracks === "function") {
            for (const track of stream.getTracks()) {
                try { track.stop(); } catch (e) {}
            }
        }
        return __tyrusWebOk(Boolean(stream));
    } catch (error) {
        const name = __tyrusWebErrorName(error);
        const code = name === "AbortError" ? "ERR_WEB_DISPLAY_CAPTURE_ABORTED"
            : name === "NotAllowedError" || name === "SecurityError" ? "ERR_WEB_DISPLAY_CAPTURE_PERMISSION_DENIED"
                : "ERR_WEB_DISPLAY_CAPTURE_REQUEST_FAILED";
        return __tyrusWebErr({ code, message: __tyrusWebErrorMessage(error) });
    }
}

export async function cachePut(cacheName, url, content) {
    if (typeof caches === "undefined") return __tyrusWebErr({ code: "ERR_WEB_CACHE_UNSUPPORTED", message: "Cache Storage is not supported by this browser." });
    if (typeof window !== "undefined" && window.isSecureContext === false) return __tyrusWebErr({ code: "ERR_WEB_CACHE_SECURE_CONTEXT", message: "Cache Storage requires a secure browser context." });
    try {
        const cache = await caches.open(cacheName);
        await cache.put(url, new Response(content, { headers: { "content-type": "text/plain" } }));
        return __tyrusWebOk(true);
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_CACHE_PUT_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export async function cacheMatch(cacheName, url) {
    if (typeof caches === "undefined") return __tyrusWebErr({ code: "ERR_WEB_CACHE_UNSUPPORTED", message: "Cache Storage is not supported by this browser." });
    if (typeof window !== "undefined" && window.isSecureContext === false) return __tyrusWebErr({ code: "ERR_WEB_CACHE_SECURE_CONTEXT", message: "Cache Storage requires a secure browser context." });
    try {
        const cache = await caches.open(cacheName);
        const res = await cache.match(url);
        return __tyrusWebOk(res ? await res.text() : "");
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_CACHE_MATCH_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export async function cacheDelete(cacheName, url) {
    if (typeof caches === "undefined") return __tyrusWebErr({ code: "ERR_WEB_CACHE_UNSUPPORTED", message: "Cache Storage is not supported by this browser." });
    if (typeof window !== "undefined" && window.isSecureContext === false) return __tyrusWebErr({ code: "ERR_WEB_CACHE_SECURE_CONTEXT", message: "Cache Storage requires a secure browser context." });
    try {
        const cache = await caches.open(cacheName);
        return __tyrusWebOk(await cache.delete(url));
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_CACHE_DELETE_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export function createContext(defaultValue) {
    return signal(defaultValue);
}

export function createStore(initial) {
    const isStoreValue = (value) => {
        if (typeof value !== "object" || value === null) return false;
        if (Array.isArray(value)) return true;
        const prototype = Object.getPrototypeOf(value);
        return prototype === Object.prototype || prototype === null;
    };
    if (!isStoreValue(initial)) {
        throw new TypeError("createStore requires a plain object or array initial value");
    }
    const [version, setVersion] = signal(0);
    const proxies = new WeakMap();
    const wrap = (target) => {
        if (!isStoreValue(target)) return target;
        const cached = proxies.get(target);
        if (cached) return cached;
        const proxy = new Proxy(target, {
            get(current, key, receiver) {
                version();
                return wrap(Reflect.get(current, key, receiver));
            },
            set(current, key, value) {
                const changed = !Object.is(current[key], value);
                const success = Array.isArray(current) && key === "length"
                    ? Reflect.set(current, key, value, current)
                    : Reflect.defineProperty(current, key, {
                        value,
                        writable: true,
                        enumerable: true,
                        configurable: true
                    });
                if (success && changed) setVersion((previous) => previous + 1);
                return success;
            },
            deleteProperty(current, key) {
                if (!Reflect.has(current, key)) return true;
                const success = Reflect.deleteProperty(current, key);
                if (success) setVersion((previous) => previous + 1);
                return success;
            },
            ownKeys(current) {
                version();
                return Reflect.ownKeys(current);
            },
            has(current, key) {
                version();
                return Reflect.has(current, key);
            },
            setPrototypeOf() {
                return false;
            }
        });
        proxies.set(target, proxy);
        return proxy;
    };
    const store = wrap(initial);
    const update = (next) => {
        const value = next;
        if (value === undefined || value === store) return;
        if (!isStoreValue(value)) {
            throw new TypeError("createStore updates must be a plain object or array");
        }
        batch(() => {
            for (const key of Reflect.ownKeys(value)) {
                store[key] = value[key];
            }
        });
    };
    return [store, update];
}

const __tyrus_shared_window_events = new Map();

function subscribeSharedWindowEvent(eventName, callback, requireOwner = true) {
    const owner = currentOwner;
    if (typeof window === "undefined" || (requireOwner && (!owner || owner.disposed))) return () => {};
    const subscription = { callback, owner: owner && !owner.disposed ? owner : null, boundary: currentErrorBoundary, suspense: currentSuspense };
    let entry = __tyrus_shared_window_events.get(eventName);
    if (!entry) {
        const subscribers = new Set();
        const listener = () => {
            for (const active of Array.from(subscribers)) {
                runWithOwner(active.owner, active.boundary, active.suspense, active.callback);
            }
        };
        entry = { subscribers, listener };
        __tyrus_shared_window_events.set(eventName, entry);
        window.addEventListener(eventName, listener, { passive: true });
    }
    entry.subscribers.add(subscription);
    return registerOwnedCleanup(() => {
        entry.subscribers.delete(subscription);
        if (entry.subscribers.size === 0) {
            window.removeEventListener(eventName, entry.listener);
            __tyrus_shared_window_events.delete(eventName);
        }
    }, owner);
}

export function windowSize() {
    const [size, setSize] = signal({ width: typeof window !== "undefined" ? window.innerWidth | 0 : 0, height: typeof window !== "undefined" ? window.innerHeight | 0 : 0 });
    if (typeof window !== "undefined" && currentOwner && !currentOwner.disposed) {
        const update = () => {
            setSize({ width: window.innerWidth | 0, height: window.innerHeight | 0 });
        };
        subscribeSharedWindowEvent("resize", update);
    }
    return [() => size().width, () => size().height];
}

export function windowScroll() {
    const [pos, setPos] = signal({ x: typeof window !== "undefined" ? (window.scrollX || window.pageXOffset || 0) | 0 : 0, y: typeof window !== "undefined" ? (window.scrollY || window.pageYOffset || 0) | 0 : 0 });
    if (typeof window !== "undefined" && currentOwner && !currentOwner.disposed) {
        const update = () => {
            setPos({ x: (window.scrollX || window.pageXOffset || 0) | 0, y: (window.scrollY || window.pageYOffset || 0) | 0 });
        };
        subscribeSharedWindowEvent("scroll", update);
    }
    return [() => pos().x, () => pos().y];
}

export function inViewport(selector) {
    const [visible, setVisible] = signal(false);
    onMount(() => {
        const el = typeof document !== "undefined" ? document.querySelector(selector) : null;
        if (!el || typeof IntersectionObserver === "undefined") return;
        const observer = new IntersectionObserver(([entry]) => {
            setVisible(entry.isIntersecting);
        });
        observer.observe(el);
        onCleanup(() => observer.disconnect());
    });
    return visible;
}

export function scrollIntoView(selector, smooth) {
    if (typeof document !== "undefined") {
        const el = document.querySelector(selector);
        if (el && el.scrollIntoView) {
            el.scrollIntoView({ behavior: smooth ? "smooth" : "auto" });
        }
    }
}

export function cryptoRandomUUID() {
    if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
        return crypto.randomUUID();
    }
    if (typeof crypto !== "undefined" && crypto.getRandomValues) {
        return "10000000-1000-4000-8000-100000000000".replace(/[018]/g, c =>
            (+c ^ crypto.getRandomValues(new Uint8Array(1))[0] & 15 >> +c / 4).toString(16)
        );
    }
    return "00000000-0000-0000-0000-000000000000";
}

export async function queryPermission(name) {
    if (typeof name !== "string" || name.trim() === "") {
        return __tyrusWebErr({ code: "ERR_WEB_PERMISSION_INVALID_NAME", message: "A non-empty browser permission name is required." });
    }
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return __tyrusWebErr({ code: "ERR_WEB_PERMISSION_SECURE_CONTEXT", message: "Permission queries require a secure browser context." });
    }
    if (typeof navigator === "undefined" || !navigator.permissions || typeof navigator.permissions.query !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_PERMISSION_QUERY_UNSUPPORTED", message: "The Permissions API is not supported by this browser." });
    }
    try {
        const permission = await navigator.permissions.query({ name });
        return __tyrusWebOk(permission.state);
    } catch (error) {
        let name = "";
        try {
            name = error && typeof error.name === "string" ? error.name : "";
        } catch (_) {}
        if (name === "NotSupportedError" || name === "TypeError") {
            return __tyrusWebErr({ code: "ERR_WEB_PERMISSION_NAME_UNSUPPORTED", message: "This browser does not support the requested permission name." });
        }
        return __tyrusWebErr({ code: "ERR_WEB_PERMISSION_QUERY_FAILED", message: "The browser could not query this permission." });
    }
}

export function deviceOrientation(callback) {
    if (typeof window === "undefined") return () => {};
    const handler = (e) => {
        if (typeof callback === "function") {
            callback(e.alpha || 0, e.beta || 0, e.gamma || 0);
        }
    };
    window.addEventListener("deviceorientation", handler);
    return registerOwnedCleanup(() => window.removeEventListener("deviceorientation", handler));
}

export function deviceMotion(callback) {
    if (typeof window === "undefined") return () => {};
    const handler = (e) => {
        if (typeof callback === "function") {
            const acc = e.accelerationIncludingGravity || e.acceleration || {};
            callback(acc.x || 0, acc.y || 0, acc.z || 0);
        }
    };
    window.addEventListener("devicemotion", handler);
    return registerOwnedCleanup(() => window.removeEventListener("devicemotion", handler));
}

export function getSearchParam(name) {
    if (typeof window === "undefined") return undefined;
    const params = new URLSearchParams(window.location.search);
    const val = params.get(name);
    return val !== null ? val : undefined;
}

export function setSearchParam(name, value) {
    if (typeof window !== "undefined") {
        const url = new URL(window.location.href);
        url.searchParams.set(name, value);
        window.history.replaceState({}, "", url.toString());
    }
}

export function getHash() {
    return typeof window !== "undefined" ? window.location.hash || "" : "";
}

export function setHash(hash) {
    if (typeof window !== "undefined") {
        window.location.hash = hash;
    }
}

export function measureText(text, font) {
    if (typeof document !== "undefined") {
        try {
            const canvas = measureText._canvas || (measureText._canvas = document.createElement("canvas"));
            const ctx = canvas.getContext("2d");
            if (ctx) {
                ctx.font = font || "16px sans-serif";
                return ctx.measureText(text).width;
            }
        } catch (_) {}
    }
    return (text ? text.length : 0) * 8.0;
}

export const createSignal = signal;
export const createEffect = effect;
export const createMemo = computed;

export async function fetchText(url, signal) {
    return __tyrusWebRequestText(url, signal);
}

export async function putJson(url, body, signal) {
    return __tyrusWebRequestJson("PUT", url, body, signal, "PUT");
}

export async function patchJson(url, body, signal) {
    return __tyrusWebRequestJson("PATCH", url, body, signal, "PATCH");
}

export async function deleteJson(url, signal) {
    return __tyrusWebRequestJson("DELETE", url, undefined, signal, "DELETE");
}

export function base64Encode(raw) {
    if (typeof btoa !== "function" || typeof TextEncoder === "undefined") return "";
    try {
        const bytes = new TextEncoder().encode(String(raw));
        let binary = "";
        for (let index = 0; index < bytes.length; index++) {
            binary += String.fromCharCode(bytes[index]);
        }
        return btoa(binary);
    } catch (_) {
        return "";
    }
}

export function base64Decode(encoded) {
    if (typeof atob !== "function" || typeof TextDecoder === "undefined") return "";
    try {
        const binary = atob(String(encoded));
        const bytes = new Uint8Array(binary.length);
        for (let index = 0; index < binary.length; index++) {
            bytes[index] = binary.charCodeAt(index);
        }
        return new TextDecoder().decode(bytes);
    } catch (_) {
        return "";
    }
}

export function encodeUri(str) {
    const value = String(str);
    try { return encodeURIComponent(value); } catch (_) { return value; }
}

export function decodeUri(str) {
    const value = String(str);
    try { return decodeURIComponent(value); } catch (_) { return value; }
}

export function createBlobUrl(content, mimeType) {
    if (typeof URL !== "undefined" && typeof Blob !== "undefined") {
        const blob = new Blob([content], { type: mimeType || "text/plain" });
        return URL.createObjectURL(blob);
    }
    return "";
}

export function revokeBlobUrl(url) {
    if (typeof URL !== "undefined" && URL.revokeObjectURL) {
        URL.revokeObjectURL(url);
    }
}

export function onVisibilityChange(callback) {
    if (typeof document === "undefined") return () => {};
    const owner = currentOwner;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    let active = true;
    const handler = () => {
        if (active && typeof callback === "function") runWithOwner(owner, boundary, suspense, () => callback(document.visibilityState === "visible"));
    };
    document.addEventListener("visibilitychange", handler);
    return registerOwnedCleanup(() => {
        active = false;
        document.removeEventListener("visibilitychange", handler);
    }, owner);
}

export function onOnlineChange(callback) {
    if (typeof window === "undefined") return () => {};
    const disposeOnline = subscribeSharedWindowEvent("online", () => {
        if (typeof callback === "function") callback(true);
    }, false);
    const disposeOffline = subscribeSharedWindowEvent("offline", () => {
        if (typeof callback === "function") callback(false);
    }, false);
    return registerOwnedCleanup(() => {
        disposeOnline();
        disposeOffline();
    });
}

export function canvasToDataUrl(selector, mimeType) {
    if (typeof document !== "undefined") {
        try {
            const el = document.querySelector(selector);
            if (el && typeof el.toDataURL === "function") return el.toDataURL(mimeType || "image/png");
        } catch (_) {}
    }
    return "";
}

export function getSelectionText() {
    if (typeof window !== "undefined" && window.getSelection) {
        const sel = window.getSelection();
        return sel ? sel.toString() : "";
    }
    return "";
}

export function clearSelection() {
    if (typeof window !== "undefined" && window.getSelection) {
        const sel = window.getSelection();
        if (sel && sel.removeAllRanges) {
            sel.removeAllRanges();
        }
    }
}

export function resetForm(selector) {
    if (typeof document !== "undefined") {
        const el = document.querySelector(selector);
        if (el && typeof el.reset === "function") {
            el.reset();
        }
    }
}

export function getHardwareConcurrency() {
    if (typeof navigator !== "undefined" && navigator.hardwareConcurrency) {
        return navigator.hardwareConcurrency | 0;
    }
    return 0;
}

export function getDeviceMemory() {
    if (typeof navigator !== "undefined" && navigator.deviceMemory) {
        return Number(navigator.deviceMemory);
    }
    return 0.0;
}

export function supportsCss(property, value) {
    if (typeof window !== "undefined" && window.CSS && typeof window.CSS.supports === "function") {
        return window.CSS.supports(property, value);
    }
    return false;
}

export async function getStorageEstimate() {
    if (typeof window !== "undefined" && window.isSecureContext === false) return __tyrusWebErr({ code: "ERR_WEB_STORAGE_SECURE_CONTEXT", message: "Storage Manager requires a secure browser context." });
    if (typeof navigator === "undefined" || !navigator.storage || typeof navigator.storage.estimate !== "function") return __tyrusWebErr({ code: "ERR_WEB_STORAGE_ESTIMATE_UNSUPPORTED", message: "Storage quota estimates are not supported by this browser." });
    try {
        const est = await navigator.storage.estimate();
        return __tyrusWebOk({ quota: Number(est.quota || 0), usage: Number(est.usage || 0) });
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_STORAGE_ESTIMATE_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export async function isStoragePersisted() {
    if (typeof window !== "undefined" && window.isSecureContext === false) return __tyrusWebErr({ code: "ERR_WEB_STORAGE_SECURE_CONTEXT", message: "Storage Manager requires a secure browser context." });
    if (typeof navigator === "undefined" || !navigator.storage || typeof navigator.storage.persisted !== "function") return __tyrusWebErr({ code: "ERR_WEB_STORAGE_PERSISTENCE_UNSUPPORTED", message: "Persistent storage status is not supported by this browser." });
    try {
        return __tyrusWebOk(Boolean(await navigator.storage.persisted()));
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_STORAGE_PERSISTENCE_STATUS_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export async function requestStoragePersistence() {
    if (typeof window !== "undefined" && window.isSecureContext === false) return __tyrusWebErr({ code: "ERR_WEB_STORAGE_SECURE_CONTEXT", message: "Storage Manager requires a secure browser context." });
    if (typeof navigator === "undefined" || !navigator.storage || typeof navigator.storage.persist !== "function") return __tyrusWebErr({ code: "ERR_WEB_STORAGE_PERSISTENCE_UNSUPPORTED", message: "Persistent storage requests are not supported by this browser." });
    try {
        return __tyrusWebOk(Boolean(await navigator.storage.persist()));
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_STORAGE_PERSISTENCE_REQUEST_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export function getElementRect(selector) {
    if (typeof document !== "undefined") {
        const el = document.querySelector(selector);
        if (el && typeof el.getBoundingClientRect === "function") {
            const r = el.getBoundingClientRect();
            return {
                x: r.x,
                y: r.y,
                width: r.width,
                height: r.height,
                top: r.top,
                right: r.right,
                bottom: r.bottom,
                left: r.left,
            };
        }
    }
    return { x: 0, y: 0, width: 0, height: 0, top: 0, right: 0, bottom: 0, left: 0 };
}

export function animateElement(selector, keyframesJson, optionsJson) {
    if (typeof document !== "undefined") {
        const el = document.querySelector(selector);
        if (el && typeof el.animate === "function") {
            try {
                const kf = JSON.parse(keyframesJson);
                const opt = optionsJson ? JSON.parse(optionsJson) : undefined;
                const anim = el.animate(kf, opt);
                return registerOwnedCleanup(() => anim.cancel());
            } catch (e) {
                return () => {};
            }
        }
    }
    return () => {};
}

export function getSpeechVoices() {
    if (typeof window !== "undefined" && window.speechSynthesis) {
        return window.speechSynthesis.getVoices().map((v) => v.name);
    }
    return [];
}

export function getScreenOrientation() {
    if (typeof screen !== "undefined" && screen.orientation && screen.orientation.type) {
        return String(screen.orientation.type);
    }
    return "landscape-primary";
}

async function lockScreenOrientationResult(orientation) {
    if (typeof window !== "undefined" && window.isSecureContext === false) return __tyrusWebErr({ code: "ERR_WEB_ORIENTATION_SECURE_CONTEXT", message: "Screen orientation locking requires a secure browser context." });
    if (typeof screen === "undefined" || !screen.orientation || typeof screen.orientation.lock !== "function") return __tyrusWebErr({ code: "ERR_WEB_ORIENTATION_UNSUPPORTED", message: "Screen orientation locking is not supported by this browser." });
    try {
        await screen.orientation.lock(orientation);
        return __tyrusWebOk(true);
    } catch (error) {
        if (error && error.name === "NotAllowedError") return __tyrusWebErr({ code: "ERR_WEB_ORIENTATION_NOT_ALLOWED", message: "Screen orientation locking requires an eligible browsing context and may require a user gesture or fullscreen mode." });
        if (error && error.name === "TypeError") return __tyrusWebErr({ code: "ERR_WEB_ORIENTATION_INVALID", message: "The requested screen orientation is invalid." });
        return __tyrusWebErr({ code: "ERR_WEB_ORIENTATION_LOCK_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export async function lockScreenOrientation(orientation) {
    return lockScreenOrientationResult(String(orientation));
}

export function unlockScreenOrientation() {
    if (typeof screen !== "undefined" && screen.orientation && typeof screen.orientation.unlock === "function") {
        screen.orientation.unlock();
    }
}

export async function copyToClipboard(text) {
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return __tyrusWebErr({ code: "ERR_WEB_CLIPBOARD_SECURE_CONTEXT", message: "Clipboard access requires a secure browser context." });
    }
    if (typeof navigator === "undefined" || !navigator.clipboard || typeof navigator.clipboard.writeText !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_CLIPBOARD_WRITE_UNSUPPORTED", message: "Clipboard writing is not supported by this browser." });
    }
    try {
        await navigator.clipboard.writeText(String(text));
        return __tyrusWebOk(true);
    } catch (error) {
        return __tyrusWebErr(__tyrusClipboardError("WRITE", error));
    }
}

export async function readFromClipboard() {
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return __tyrusWebErr({ code: "ERR_WEB_CLIPBOARD_SECURE_CONTEXT", message: "Clipboard access requires a secure browser context." });
    }
    if (typeof navigator === "undefined" || !navigator.clipboard || typeof navigator.clipboard.readText !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_CLIPBOARD_READ_UNSUPPORTED", message: "Clipboard reading is not supported by this browser." });
    }
    try {
        return __tyrusWebOk(await navigator.clipboard.readText());
    } catch (error) {
        return __tyrusWebErr(__tyrusClipboardError("READ", error));
    }
}

function __tyrusClipboardError(action, error) {
    let name = "";
    try {
        name = error && typeof error.name === "string" ? error.name : "";
    } catch (_) {}
    if (name === "NotAllowedError") {
        return { code: "ERR_WEB_CLIPBOARD_PERMISSION_DENIED", message: "The browser denied clipboard access. Retry from a user gesture after granting permission." };
    }
    if (name === "AbortError") {
        return { code: "ERR_WEB_CLIPBOARD_ABORTED", message: "The browser cancelled the clipboard operation." };
    }
    if (name === "SecurityError") {
        return { code: "ERR_WEB_CLIPBOARD_SECURE_CONTEXT", message: "Clipboard access was blocked by the browser security context or policy." };
    }
    return {
        code: action === "WRITE" ? "ERR_WEB_CLIPBOARD_WRITE_FAILED" : "ERR_WEB_CLIPBOARD_READ_FAILED",
        message: action === "WRITE" ? "The clipboard write operation failed." : "The clipboard read operation failed.",
    };
}

export function watch(accessor, callback) {
    if (typeof accessor !== "function" || typeof callback !== "function") return () => {};
    let prev;
    let initialized = false;
    return effect(() => {
        const current = accessor();
        if (initialized) {
            untrack(() => callback(current, prev));
        } else {
            initialized = true;
        }
        prev = current;
    });
}

export function createPrevious(accessor) {
    if (typeof accessor !== "function") return () => null;
    let prev = null;
    let curr = accessor();
    effect(() => {
        const next = accessor();
        prev = curr;
        curr = next;
    });
    return () => prev;
}

export function addClass(selector, className) {
    if (typeof document !== "undefined" && selector && className) {
        const el = document.querySelector(selector);
        if (el) el.classList.add(className);
    }
}

export function removeClass(selector, className) {
    if (typeof document !== "undefined" && selector && className) {
        const el = document.querySelector(selector);
        if (el) el.classList.remove(className);
    }
}

export function toggleClass(selector, className) {
    if (typeof document !== "undefined" && selector && className) {
        const el = document.querySelector(selector);
        if (el) return el.classList.toggle(className);
    }
    return false;
}

export function hasClass(selector, className) {
    if (typeof document !== "undefined" && selector && className) {
        const el = document.querySelector(selector);
        if (el) return el.classList.contains(className);
    }
    return false;
}

export function getElementText(selector) {
    if (typeof document !== "undefined" && selector) {
        const el = document.querySelector(selector);
        if (el) return el.textContent || "";
    }
    return "";
}

export function setElementText(selector, text) {
    if (typeof document !== "undefined" && selector) {
        const el = document.querySelector(selector);
        if (el) el.textContent = String(text != null ? text : "");
    }
}

export function getElementValue(selector) {
    if (typeof document !== "undefined" && selector) {
        const el = document.querySelector(selector);
        if (el && "value" in el) return String(el.value || "");
    }
    return "";
}

export function setElementValue(selector, value) {
    if (typeof document !== "undefined" && selector) {
        const el = document.querySelector(selector);
        if (el && "value" in el) el.value = String(value != null ? value : "");
    }
}

export function getElementAttribute(selector, name) {
    if (typeof document !== "undefined" && selector && name) {
        const el = document.querySelector(selector);
        if (el) return el.getAttribute(name);
    }
    return null;
}

export function setElementAttribute(selector, name, value) {
    if (typeof document !== "undefined" && selector && name) {
        const el = document.querySelector(selector);
        if (el) el.setAttribute(name, String(value != null ? value : ""));
    }
}

export function removeElementAttribute(selector, name) {
    if (typeof document !== "undefined" && selector && name) {
        const el = document.querySelector(selector);
        if (el) el.removeAttribute(name);
    }
}

export function hasElementAttribute(selector, name) {
    if (typeof document !== "undefined" && selector && name) {
        const el = document.querySelector(selector);
        if (el) return el.hasAttribute(name);
    }
    return false;
}

export function getFormData(selector) {
    if (typeof document !== "undefined" && selector) {
        const el = document.querySelector(selector);
        if (el && el instanceof HTMLFormElement) {
            const fd = new FormData(el);
            const obj = Object.create(null);
            fd.forEach((val, key) => {
                const value = typeof File !== "undefined" && val instanceof File
                    ? { name: val.name, type: val.type, size: val.size, lastModified: val.lastModified }
                    : String(val);
                if (!Object.prototype.hasOwnProperty.call(obj, key)) obj[key] = value;
                else if (Array.isArray(obj[key])) obj[key].push(value);
                else obj[key] = [obj[key], value];
            });
            return JSON.stringify(obj);
        }
    }
    return "{}";
}

export function serializeForm(selector) {
    if (typeof document !== "undefined" && selector) {
        const el = document.querySelector(selector);
        if (el && el instanceof HTMLFormElement) {
            const fd = new FormData(el);
            const params = new URLSearchParams();
            fd.forEach((val, key) => { params.append(key, String(val)); });
            return params.toString();
        }
    }
    return "";
}

export function playTone(freq, durationMs, typeName) {
    if (typeof window !== "undefined") {
        const AudioCtx = window.AudioContext || window.webkitAudioContext;
        if (AudioCtx) {
            try {
                if (!__tyrus_audio_ctx || __tyrus_audio_ctx.state === "closed") {
                    __tyrus_audio_ctx = new AudioCtx();
                    __tyrus_analyser = null;
                }
                const ctx = __tyrus_audio_ctx;
                if (ctx.state === "suspended" && typeof ctx.resume === "function") ctx.resume().catch(() => {});
                if (!__tyrus_analyser) __tyrus_analyser = ctx.createAnalyser();
                __tyrus_analyser.fftSize = 2048;
                const osc = ctx.createOscillator();
                __tyrus_track_audio_oscillator(osc);
                const gain = ctx.createGain();
                osc.type = (typeName && String(typeName)) || "sine";
                osc.frequency.setValueAtTime(Number(freq) || 440, ctx.currentTime);
                gain.gain.setValueAtTime(0.1, ctx.currentTime);
                gain.gain.exponentialRampToValueAtTime(0.0001, ctx.currentTime + (Number(durationMs) || 200) / 1000);
                osc.connect(gain);
                gain.connect(__tyrus_analyser);
                __tyrus_analyser.connect(ctx.destination);
                osc.start();
                osc.stop(ctx.currentTime + (Number(durationMs) || 200) / 1000);
            } catch (e) {}
        }
    }
}

export function performanceMark(markName) {
    if (typeof performance !== "undefined" && typeof performance.mark === "function" && markName) {
        try {
            performance.mark(String(markName));
        } catch (e) {}
    }
}

export function performanceMeasure(measureName, startMark, endMark) {
    if (typeof performance !== "undefined" && typeof performance.measure === "function" && measureName) {
        try {
            const entry = startMark
                ? (endMark ? performance.measure(measureName, startMark, endMark) : performance.measure(measureName, startMark))
                : performance.measure(measureName);
            if (entry && typeof entry.duration === "number") return entry.duration;
            const entries = performance.getEntriesByName(measureName, "measure");
            if (entries.length > 0) return entries[entries.length - 1].duration;
        } catch (e) {}
    }
    return 0.0;
}

export function clearPerformanceMarks(name) {
    if (typeof performance !== "undefined" && typeof performance.clearMarks === "function") {
        try {
            if (name) performance.clearMarks(String(name));
            else performance.clearMarks();
        } catch (e) {}
    }
}

export function clearPerformanceMeasures(name) {
    if (typeof performance !== "undefined" && typeof performance.clearMeasures === "function") {
        try {
            if (name) performance.clearMeasures(String(name));
            else performance.clearMeasures();
        } catch (e) {}
    }
}

export function calculateVirtualWindow(totalItems, itemHeight, viewportHeight, scrollTop, overscan) {
    const maxI32 = 2147483647;
    const integerInRange = (value, fallback, min, max) => {
        const number = Number(value);
        if (!Number.isFinite(number)) return fallback;
        return Math.min(max, Math.max(min, Math.trunc(number)));
    };
    const total = integerInRange(totalItems, 0, 0, maxI32);
    const itemH = integerInRange(itemHeight, 1, 1, maxI32);
    const viewH = integerInRange(viewportHeight, 0, 0, maxI32);
    const requestedScroll = integerInRange(scrollTop, 0, 0, maxI32);
    const pad = integerInRange(overscan != null ? overscan : 3, 3, 0, maxI32);

    const totalHeight = Math.min(maxI32, total * itemH);
    const maxScroll = Math.max(0, totalHeight - viewH);
    const scroll = Math.min(requestedScroll, maxScroll);
    const startIndex = Math.min(total, Math.max(0, Math.floor(scroll / itemH) - pad));
    const visibleCount = Math.ceil(viewH / itemH);
    const endIndex = Math.min(total, startIndex + visibleCount + pad * 2);
    const offsetY = Math.min(maxI32, startIndex * itemH);

    return {
        startIndex,
        endIndex,
        offsetY,
        totalHeight,
    };
}

export function buildUrl(base, paramsJson) {
    const urlStr = String(base || "");
    if (!paramsJson) return urlStr;
    try {
        const params = JSON.parse(paramsJson);
        const url = new URL(urlStr, typeof window !== "undefined" ? window.location.href : "http://localhost");
        for (const k of Object.keys(params)) {
            url.searchParams.set(k, String(params[k]));
        }
        return urlStr.startsWith("/") ? url.pathname + url.search : url.toString();
    } catch (e) {
        return urlStr;
    }
}

export function matchRoute(pattern, path) {
    const params = __tyrus_match_path(pattern, path);
    return params === null ? null : JSON.stringify(params);
}

export function setElementStyle(selector, property, value) {
    if (typeof document !== "undefined" && selector && property) {
        const el = document.querySelector(selector);
        if (el && el.style) el.style.setProperty(property, String(value != null ? value : ""));
    }
}

export function getElementStyle(selector, property) {
    if (typeof window !== "undefined" && selector && property) {
        const el = document.querySelector(selector);
        if (el) return window.getComputedStyle(el).getPropertyValue(property) || "";
    }
    return "";
}

export function insertHtml(selector, position, html) {
    if (typeof document !== "undefined" && selector && position) {
        const el = document.querySelector(selector);
        if (el) el.insertAdjacentHTML(position, String(html || ""));
    }
}

export function removeElement(selector) {
    if (typeof document !== "undefined" && selector) {
        const el = document.querySelector(selector);
        if (el) el.remove();
    }
}

export async function cryptoDigest(algorithm, data) {
    if (typeof crypto === "undefined" || !crypto.subtle || typeof crypto.subtle.digest !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_CRYPTO_UNSUPPORTED", message: "Web Crypto digest is not supported in this browser context." });
    }
    try {
        const enc = new TextEncoder();
        const buf = await crypto.subtle.digest(String(algorithm || "SHA-256"), enc.encode(String(data || "")));
        const digest = Array.from(new Uint8Array(buf)).map((b) => b.toString(16).padStart(2, "0")).join("");
        return __tyrusWebOk(digest);
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_CRYPTO_DIGEST_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export function cryptoRandomBytes(length) {
    const len = Math.max(0, Number(length) || 0);
    if (typeof crypto !== "undefined" && typeof crypto.getRandomValues === "function" && len > 0) {
        const bytes = new Uint8Array(len);
        crypto.getRandomValues(bytes);
        return Array.from(bytes).map((b) => b.toString(16).padStart(2, "0")).join("");
    }
    return "";
}

export function formatNumber(value, locale, currency) {
    const val = Number(value) || 0;
    try {
        const loc = locale ? String(locale) : undefined;
        if (currency) {
            return new Intl.NumberFormat(loc, { style: "currency", currency: String(currency) }).format(val);
        }
        return new Intl.NumberFormat(loc).format(val);
    } catch (e) {
        return String(val);
    }
}

export function formatDateTime(epochMs, locale, dateStyle) {
    const val = Number(epochMs) || 0;
    try {
        const loc = locale ? String(locale) : undefined;
        const style = (dateStyle && String(dateStyle)) || "medium";
        return new Intl.DateTimeFormat(loc, { dateStyle: style, timeStyle: style }).format(new Date(val));
    } catch (e) {
        return new Date(val).toISOString();
    }
}

export function formatDate(epochMs, locale, dateStyle) {
    const val = Number(epochMs) || 0;
    try {
        const loc = locale ? String(locale) : undefined;
        const style = (dateStyle && String(dateStyle)) || "medium";
        return new Intl.DateTimeFormat(loc, { dateStyle: style }).format(new Date(val));
    } catch (e) {
        return new Date(val).toISOString().slice(0, 10);
    }
}

export function currentDate() {
    const now = new Date();
    const pad = (value, width) => String(value).padStart(width, "0");
    return {
        year: now.getFullYear(),
        month: now.getMonth() + 1,
        day: now.getDate(),
        weekday: now.getDay() || 7,
        hour: now.getHours(),
        minute: now.getMinutes(),
        second: now.getSeconds(),
        isoDate: `${pad(now.getFullYear(), 4)}-${pad(now.getMonth() + 1, 2)}-${pad(now.getDate(), 2)}`,
        epochMs: now.getTime(),
    };
}

export function queryElement(selector) {
    if (typeof document === "undefined") return undefined;
    try {
        return document.querySelector(String(selector)) ?? undefined;
    } catch (_) {
        return undefined;
    }
}

function __tyrusReadFile(file, method) {
    if (typeof FileReader === "undefined") {
        return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_FILE_READ_UNSUPPORTED", message: "Reading files is not supported by this browser." }));
    }
    return new Promise((resolve) => {
        const reader = new FileReader();
        const fail = (error) => resolve(__tyrusWebErr({ code: "ERR_WEB_FILE_READ_FAILED", message: __tyrusWebErrorMessage(error) }));
        reader.onload = () => resolve(__tyrusWebOk(String(reader.result ?? "")));
        reader.onerror = () => fail(reader.error);
        try {
            reader[method](file);
        } catch (error) {
            fail(error);
        }
    });
}

export function readFileAsText(file) {
    return __tyrusReadFile(file, "readAsText");
}

export function readFileAsDataUrl(file) {
    return __tyrusReadFile(file, "readAsDataURL");
}

export function formatRelativeTime(value, unit, locale) {
    const val = Number(value) || 0;
    const u = String(unit || "day");
    try {
        const loc = locale ? String(locale) : undefined;
        return new Intl.RelativeTimeFormat(loc, { numeric: "auto" }).format(val, u);
    } catch (e) {
        return val + " " + u;
    }
}

export function getDevicePixelRatio() {
    if (typeof window !== "undefined" && window.devicePixelRatio) {
        return Number(window.devicePixelRatio);
    }
    return 1.0;
}

export function isTouchDevice() {
    if (typeof window !== "undefined") {
        return "ontouchstart" in window || (navigator && navigator.maxTouchPoints > 0);
    }
    return false;
}

export async function idbGetAllKeys() {
    try {
        const db = await __open_tyrus_idb();
        const tx = db.transaction(__TYRUS_IDB_STORE, "readonly");
        const request = tx.objectStore(__TYRUS_IDB_STORE).getAllKeys();
        let keys = [];
        request.onsuccess = () => { keys = Array.from(request.result || []).map(String); };
        return __watch_tyrus_idb_transaction(db, tx, [], () => keys);
    } catch (error) {
        return __tyrusWebErr(error && error.code ? error : { code: "ERR_WEB_INDEXEDDB_OPEN_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export async function idbCount() {
    try {
        const db = await __open_tyrus_idb();
        const tx = db.transaction(__TYRUS_IDB_STORE, "readonly");
        const request = tx.objectStore(__TYRUS_IDB_STORE).count();
        let count = 0;
        request.onsuccess = () => { count = Number(request.result) || 0; };
        return __watch_tyrus_idb_transaction(db, tx, 0, () => count);
    } catch (error) {
        return __tyrusWebErr(error && error.code ? error : { code: "ERR_WEB_INDEXEDDB_OPEN_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export async function compressString(data, format) {
    if (typeof CompressionStream === "undefined") {
        return __tyrusWebErr({ code: "ERR_WEB_COMPRESSION_UNSUPPORTED", message: "CompressionStream is not supported by this browser." });
    }
    const normalizedFormat = (format && String(format)) || "gzip";
    if (!["gzip", "deflate", "deflate-raw"].includes(normalizedFormat)) {
        return __tyrusWebErr({ code: "ERR_WEB_COMPRESSION_FORMAT_UNSUPPORTED", message: `Compression format '${normalizedFormat}' is not supported.` });
    }
    try {
        const enc = new TextEncoder();
        const stream = new CompressionStream(normalizedFormat);
        const writer = stream.writable.getWriter();
        const write = writer.write(enc.encode(String(data || "")));
        const close = writer.close();
        const output = new Response(stream.readable).arrayBuffer();
        await Promise.all([write, close]);
        const bytes = new Uint8Array(await output);
        let binary = "";
        for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i]);
        return __tyrusWebOk(btoa(binary));
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_COMPRESSION_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export async function decompressString(base64Data, format) {
    if (typeof DecompressionStream === "undefined") {
        return __tyrusWebErr({ code: "ERR_WEB_DECOMPRESSION_UNSUPPORTED", message: "DecompressionStream is not supported by this browser." });
    }
    const normalizedFormat = (format && String(format)) || "gzip";
    if (!["gzip", "deflate", "deflate-raw"].includes(normalizedFormat)) {
        return __tyrusWebErr({ code: "ERR_WEB_DECOMPRESSION_FORMAT_UNSUPPORTED", message: `Decompression format '${normalizedFormat}' is not supported.` });
    }
    try {
        const binary = atob(String(base64Data || ""));
        const bytes = new Uint8Array(binary.length);
        for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
        const stream = new DecompressionStream(normalizedFormat);
        const writer = stream.writable.getWriter();
        const write = writer.write(bytes);
        const close = writer.close();
        const output = new Response(stream.readable).text();
        await Promise.all([write, close]);
        return __tyrusWebOk(await output);
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_DECOMPRESSION_INVALID_DATA", message: __tyrusWebErrorMessage(error) });
    }
}

export async function requestPointerLock(selector) {
    if (typeof document === "undefined") {
        return __tyrusWebErr({ code: "ERR_WEB_POINTER_LOCK_UNSUPPORTED", message: "Pointer Lock requires a browser document." });
    }
    if (!selector) {
        return __tyrusWebErr({ code: "ERR_WEB_POINTER_LOCK_INVALID_SELECTOR", message: "A non-empty selector is required for Pointer Lock." });
    }
    let element;
    try {
        element = document.querySelector(String(selector));
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_POINTER_LOCK_INVALID_SELECTOR", message: __tyrusWebErrorMessage(error) });
    }
    if (!element) {
        return __tyrusWebErr({ code: "ERR_WEB_POINTER_LOCK_TARGET_NOT_FOUND", message: `No element matches selector '${String(selector)}'.` });
    }
    if (typeof element.requestPointerLock !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_POINTER_LOCK_UNSUPPORTED", message: "Pointer Lock is not supported by this browser or element." });
    }
    try {
        await element.requestPointerLock();
        return __tyrusWebOk(true);
    } catch (error) {
        const code = __tyrusWebErrorName(error) === "NotAllowedError"
            ? "ERR_WEB_POINTER_LOCK_DENIED"
            : "ERR_WEB_POINTER_LOCK_REQUEST_FAILED";
        return __tyrusWebErr({ code, message: __tyrusWebErrorMessage(error) });
    }
}

export function exitPointerLock() {
    if (typeof document !== "undefined" && typeof document.exitPointerLock === "function") {
        document.exitPointerLock();
    }
}

export function isPointerLocked() {
    if (typeof document !== "undefined") {
        return !!document.pointerLockElement;
    }
    return false;
}

export function getGamepadCount() {
    if (typeof navigator !== "undefined" && typeof navigator.getGamepads === "function") {
        return Array.from(navigator.getGamepads() || []).filter(Boolean).length;
    }
    return 0;
}

export function scrollToElement(selector, behavior) {
    if (typeof document !== "undefined" && selector) {
        const el = document.querySelector(selector);
        if (el && typeof el.scrollIntoView === "function") {
            el.scrollIntoView({ behavior: (behavior && String(behavior)) || "smooth" });
        }
    }
}

export function encodeUriComponent(val) {
    try {
        return encodeURIComponent(String(val != null ? val : ""));
    } catch (e) {
        return String(val != null ? val : "");
    }
}

export function decodeUriComponent(val) {
    try {
        return decodeURIComponent(String(val != null ? val : ""));
    } catch (e) {
        return String(val != null ? val : "");
    }
}

export function getReferrer() {
    if (typeof document !== "undefined" && document.referrer) {
        return String(document.referrer);
    }
    return "";
}

export async function sleep(ms) {
    const delay = Math.max(0, Number(ms) || 0);
    return new Promise(resolve => setTimeout(resolve, delay));
}

export async function playAudio(url) {
    if (typeof Audio === "undefined") {
        return __tyrusWebErr({ code: "ERR_WEB_AUDIO_UNSUPPORTED", message: "The HTML Audio API is not supported by this browser." });
    }
    if (!url) {
        return __tyrusWebErr({ code: "ERR_WEB_AUDIO_INVALID_URL", message: "A non-empty audio URL is required." });
    }
    let audio;
    try {
        audio = new Audio(String(url));
        __tyrus_active_audio_elements.add(audio);
        const dispose = registerOwnedCleanup(() => {
            try { audio.pause(); audio.currentTime = 0; } catch (_) {}
            __tyrus_active_audio_elements.delete(audio);
            __tyrus_audio_element_disposers.delete(audio);
        });
        __tyrus_audio_element_disposers.set(audio, dispose);
        audio.onended = () => dispose();
        await audio.play();
        return __tyrusWebOk(undefined);
    } catch (error) {
        if (audio) {
            const dispose = __tyrus_audio_element_disposers.get(audio);
            if (dispose) dispose();
        }
        const code = __tyrusWebErrorName(error) === "NotAllowedError"
            ? "ERR_WEB_AUDIO_PLAYBACK_DENIED"
            : __tyrusWebErrorName(error) === "NotSupportedError"
                ? "ERR_WEB_AUDIO_FORMAT_UNSUPPORTED"
                : "ERR_WEB_AUDIO_PLAYBACK_FAILED";
        return __tyrusWebErr({ code, message: __tyrusWebErrorMessage(error) });
    }
}

export function scrollToTop() {
    if (typeof window !== "undefined" && typeof window.scrollTo === "function") {
        window.scrollTo({ top: 0, behavior: "smooth" });
    }
}

export function scrollToBottom() {
    if (typeof window !== "undefined" && typeof window.scrollTo === "function") {
        const height = typeof document !== "undefined" && document.body ? document.body.scrollHeight : 999999;
        window.scrollTo({ top: height, behavior: "smooth" });
    }
}

export function setDocumentFavicon(url) {
    if (typeof document !== "undefined" && url) {
        try {
            let link = document.querySelector("link[rel*='icon']");
            if (!link) {
                link = document.createElement("link");
                link.type = "image/x-icon";
                link.rel = "shortcut icon";
                document.getElementsByTagName("head")[0].appendChild(link);
            }
            link.href = String(url);
        } catch (_) {
        }
    }
}

export function getConnectionEffectiveType() {
    if (typeof navigator !== "undefined" && navigator.connection && navigator.connection.effectiveType) {
        return String(navigator.connection.effectiveType);
    }
    return "unknown";
}

export function getConnectionSaveData() {
    if (typeof navigator !== "undefined" && navigator.connection) {
        return Boolean(navigator.connection.saveData);
    }
    return false;
}

export function isWebGlSupported() {
    if (typeof window !== "undefined") {
        try {
            const canvas = document.createElement("canvas");
            return Boolean(window.WebGLRenderingContext && (canvas.getContext("webgl") || canvas.getContext("experimental-webgl")));
        } catch (e) {
            return false;
        }
    }
    return false;
}

export function isWebGpuSupported() {
    if (typeof navigator !== "undefined") {
        return Boolean(navigator.gpu);
    }
    return false;
}

export function isWasmSupported() {
    if (typeof WebAssembly !== "undefined") {
        return typeof WebAssembly.instantiate === "function";
    }
    return false;
}

export function isServiceWorkerSupported() {
    if (typeof navigator !== "undefined") {
        return "serviceWorker" in navigator;
    }
    return false;
}

export function isWebAudioSupported() {
    if (typeof window !== "undefined") {
        return Boolean(window.AudioContext || window.webkitAudioContext);
    }
    return false;
}

export function isIndexedDbSupported() {
    if (typeof window !== "undefined") {
        return Boolean(window.indexedDB);
    }
    return false;
}

export function isLocalStorageSupported() {
    if (typeof window !== "undefined") {
        try {
            return Boolean(window.localStorage);
        } catch (e) {
            return false;
        }
    }
    return false;
}

export function isSessionStorageSupported() {
    if (typeof window !== "undefined") {
        try {
            return Boolean(window.sessionStorage);
        } catch (e) {
            return false;
        }
    }
    return false;
}

export function isNotificationsSupported() {
    if (typeof window !== "undefined") {
        return Boolean(window.Notification);
    }
    return false;
}

export function isGeolocationSupported() {
    if (typeof navigator !== "undefined") {
        return "geolocation" in navigator;
    }
    return false;
}

export function onClickOutside(selector, handler) {
    if (typeof document === "undefined" || !selector || typeof handler !== "function") return () => {};
    const listener = (e) => {
        const el = document.querySelector(selector);
        if (el && !el.contains(e.target)) {
            handler();
        }
    };
    document.addEventListener("pointerdown", listener, true);
    return registerOwnedCleanup(() => {
        document.removeEventListener("pointerdown", listener, true);
    });
}

export function onHover(selector, onEnter, onLeave) {
    if (typeof document === "undefined" || !selector) return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};
    const enter = () => { if (typeof onEnter === "function") onEnter(); };
    const leave = () => { if (typeof onLeave === "function") onLeave(); };
    el.addEventListener("mouseenter", enter);
    el.addEventListener("mouseleave", leave);
    return registerOwnedCleanup(() => {
        el.removeEventListener("mouseenter", enter);
        el.removeEventListener("mouseleave", leave);
    });
}

export function createInfiniteScroll(selector, onLoadMore, distance) {
    if (typeof window === "undefined" || !selector || typeof onLoadMore !== "function") return () => {};
    const threshold = Number(distance) || 150;
    const el = document.querySelector(selector);
    let target = el || window;
    let loading = false;
    const checkScroll = () => {
        if (loading) return;
        const scrollHeight = el ? el.scrollHeight : document.documentElement.scrollHeight;
        const scrollTop = el ? el.scrollTop : window.scrollY;
        const clientHeight = el ? el.clientHeight : window.innerHeight;
        if (scrollHeight - (scrollTop + clientHeight) <= threshold) {
            loading = true;
            try {
                const res = onLoadMore();
                if (res instanceof Promise) {
                    res.finally(() => { loading = false; });
                } else {
                    loading = false;
                }
            } catch (e) {
                loading = false;
            }
        }
    };
    target.addEventListener("scroll", checkScroll, { passive: true });
    return registerOwnedCleanup(() => {
        target.removeEventListener("scroll", checkScroll);
    });
}

export function escapeHtml(raw) {
    const s = String(raw != null ? raw : "");
    return s.replace(/&/g, "&amp;")
            .replace(/</g, "&lt;")
            .replace(/>/g, "&gt;")
            .replace(/"/g, "&quot;")
            .replace(/'/g, "&#039;");
}

export function unescapeHtml(escaped) {
    const s = String(escaped != null ? escaped : "");
    const entities = { "&amp;": "&", "&lt;": "<", "&gt;": ">", "&quot;": '"', "&#039;": "'" };
    return s.replace(/&(?:amp|lt|gt|quot|#039);/g, (entity) => entities[entity]);
}

export function stripHtml(html) {
    const s = String(html != null ? html : "");
    return s.replace(/<[^>]*>?/gm, "");
}

const __TYRUS_SAFE_HTML_TAGS = new Set([
    "a", "abbr", "b", "blockquote", "br", "code", "del", "div", "em",
    "h1", "h2", "h3", "h4", "h5", "h6", "hr", "i", "img", "li",
    "ol", "p", "pre", "s", "span", "strong", "sub", "sup", "table",
    "tbody", "td", "th", "thead", "time", "tr", "ul"
]);
const __TYRUS_DROP_HTML_CONTENT_TAGS = new Set([
    "iframe", "math", "object", "script", "style", "svg", "template"
]);
const __TYRUS_SAFE_HTML_GLOBAL_ATTRIBUTES = new Set([
    "class", "dir", "lang", "role", "title"
]);

function __tyrus_safe_html_url(value) {
    const normalized = String(value).replace(/[\u0000-\u0020\u007f]/g, "").trim();
    if (!normalized || normalized.includes("\\")) return false;
    if (/^(https?:|mailto:|tel:)/i.test(normalized)) return true;
    if (/^[a-z][a-z0-9+.-]*:/i.test(normalized) || normalized.startsWith("//")) return false;
    return true;
}

function __tyrus_copy_safe_html_children(source, destination) {
    for (const child of Array.from(source.childNodes || [])) {
        if (child.nodeType === 3) {
            destination.appendChild(document.createTextNode(child.nodeValue || ""));
            continue;
        }
        if (child.nodeType !== 1) continue;
        const tag = String(child.localName || child.tagName || "").toLowerCase();
        if (__TYRUS_DROP_HTML_CONTENT_TAGS.has(tag)) continue;
        if (!__TYRUS_SAFE_HTML_TAGS.has(tag)) {
            __tyrus_copy_safe_html_children(child, destination);
            continue;
        }

        const clean = document.createElement(tag);
        for (const attribute of Array.from(child.attributes || [])) {
            const name = String(attribute.name || "").toLowerCase();
            const value = String(attribute.value || "");
            const globalAllowed = __TYRUS_SAFE_HTML_GLOBAL_ATTRIBUTES.has(name)
                || name.startsWith("aria-") || name.startsWith("data-");
            const tagAllowed = (tag === "a" && ["href", "target", "rel"].includes(name))
                || (tag === "img" && ["src", "alt", "width", "height"].includes(name))
                || ((tag === "td" || tag === "th") && ["colspan", "rowspan"].includes(name))
                || (tag === "time" && name === "datetime");
            if (!globalAllowed && !tagAllowed) continue;
            if ((name === "href" || name === "src") && !__tyrus_safe_html_url(value)) continue;
            if ((name === "width" || name === "height" || name === "colspan" || name === "rowspan")
                && !/^[1-9][0-9]{0,3}$/.test(value)) continue;
            if (name === "target" && !["_blank", "_self", "_parent", "_top"].includes(value.toLowerCase())) continue;
            clean.setAttribute(name, value);
        }
        if (tag === "a" && String(clean.getAttribute("target") || "").toLowerCase() === "_blank") {
            const rel = new Set(String(clean.getAttribute("rel") || "").toLowerCase().split(/\s+/).filter(Boolean));
            rel.delete("opener");
            rel.add("noopener");
            rel.add("noreferrer");
            clean.setAttribute("rel", Array.from(rel).join(" "));
        }
        __tyrus_copy_safe_html_children(child, clean);
        destination.appendChild(clean);
    }
}

export function sanitizeHtml(html) {
    const source = String(html != null ? html : "");
    if (typeof DOMParser === "undefined" || typeof document === "undefined") {
        return __tyrus_safe_html_value(escapeHtml(source));
    }
    const parsed = new DOMParser().parseFromString(__tyrus_safe_html_value(source), "text/html");
    const output = document.createElement("div");
    __tyrus_copy_safe_html_children(parsed.body, output);
    return __tyrus_safe_html_value(output.innerHTML);
}

let __tyrus_safe_html_policy;
function __tyrus_safe_html_value(value) {
    if (typeof trustedTypes === "undefined") return value;
    if (!__tyrus_safe_html_policy) {
        __tyrus_safe_html_policy = trustedTypes.createPolicy("tyrus-web", {
            createHTML: (html) => html,
        });
    }
    return __tyrus_safe_html_policy.createHTML(String(value));
}

export function escapeHtmlToSafeHtml(text) {
    return __tyrus_safe_html_value(escapeHtml(String(text != null ? text : "")));
}

export function truncate(text, maxLength, suffix) {
    const s = String(text != null ? text : "");
    const limit = Math.max(0, Number(maxLength) || 0);
    const suf = suffix != null ? String(suffix) : "...";
    if (s.length <= limit) return s;
    if (suf.length >= limit) return suf.slice(0, limit);
    return s.slice(0, Math.max(0, limit - suf.length)) + suf;
}

export function slugify(text) {
    const s = String(text != null ? text : "");
    return s.toLowerCase()
            .normalize("NFKD")
            .replace(/[\u0300-\u036f]/g, "")
            .trim()
            .replace(/[^\w\s-]/g, "")
            .replace(/[\s_-]+/g, "-")
            .replace(/^-+|-+$/g, "");
}

export function hexToRgb(hex) {
    let c = String(hex || "").trim().replace(/^#/, "");
    if (c.length === 3) c = c.split("").map(x => x + x).join("");
    if (!/^[0-9a-fA-F]{6}$/.test(c)) return "rgb(0, 0, 0)";
    const num = parseInt(c, 16);
    return "rgb(" + ((num >> 16) & 255) + ", " + ((num >> 8) & 255) + ", " + (num & 255) + ")";
}

export function rgbToHex(r, g, b) {
    const clamp = (v) => Math.max(0, Math.min(255, Math.round(Number(v) || 0)));
    const toHex = (n) => n.toString(16).padStart(2, "0");
    return "#" + toHex(clamp(r)) + toHex(clamp(g)) + toHex(clamp(b));
}

export function isDarkColor(hex) {
    let c = String(hex || "").trim().replace(/^#/, "");
    if (c.length === 3) c = c.split("").map(x => x + x).join("");
    if (!/^[0-9a-fA-F]{6}$/.test(c)) return false;
    const num = parseInt(c, 16);
    const r = (num >> 16) & 255;
    const g = (num >> 8) & 255;
    const b = num & 255;
    const luminance = (0.299 * r) + (0.587 * g) + (0.114 * b);
    return luminance < 128;
}

export function adjustBrightness(hex, percent) {
    let c = String(hex || "").trim().replace(/^#/, "");
    if (c.length === 3) c = c.split("").map(x => x + x).join("");
    if (!/^[0-9a-fA-F]{6}$/.test(c)) return "#000000";
    const num = parseInt(c, 16);
    const factor = 1 + ((Number(percent) || 0) / 100);
    const clamp = (v) => Math.max(0, Math.min(255, Math.round(v)));
    const r = clamp(((num >> 16) & 255) * factor);
    const g = clamp(((num >> 8) & 255) * factor);
    const b = clamp((num & 255) * factor);
    const toHex = (n) => n.toString(16).padStart(2, "0");
    return "#" + toHex(r) + toHex(g) + toHex(b);
}

export function downloadBlob(content, filename, mimeType) {
    if (typeof document === "undefined") return;
    try {
        const mime = mimeType ? String(mimeType) : "text/plain;charset=utf-8";
        const blob = new Blob([String(content != null ? content : "")], { type: mime });
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = String(filename || "download.txt");
        document.body.appendChild(a);
        a.click();
        document.body.removeChild(a);
        URL.revokeObjectURL(url);
    } catch (e) {}
}

export function setElementStyles(selector, stylesJson) {
    if (typeof document === "undefined" || !selector || !stylesJson) return;
    try {
        const el = document.querySelector(selector);
        if (!el || !el.style) return;
        const styles = typeof stylesJson === "string" ? JSON.parse(stylesJson) : stylesJson;
        for (const [k, v] of Object.entries(styles)) {
            el.style.setProperty(k, String(v != null ? v : ""));
        }
    } catch (e) {}
}

export function getElementScroll(selector) {
    if (typeof document === "undefined" || !selector) return "{\"x\":0,\"y\":0}";
    const el = document.querySelector(selector);
    if (!el) return "{\"x\":0,\"y\":0}";
    return JSON.stringify({ x: el.scrollLeft, y: el.scrollTop });
}

export function setElementScroll(selector, x, y, behavior) {
    if (typeof document === "undefined" || !selector) return;
    const el = document.querySelector(selector);
    if (!el || typeof el.scrollTo !== "function") return;
    el.scrollTo({
        left: Number(x) || 0,
        top: Number(y) || 0,
        behavior: (behavior && String(behavior)) || "smooth"
    });
}

export function isPictureInPictureSupported() {
    if (typeof document !== "undefined") {
        return Boolean(document.pictureInPictureEnabled);
    }
    return false;
}

export function isPictureInPictureActive() {
    if (typeof document !== "undefined") {
        return Boolean(document.pictureInPictureElement);
    }
    return false;
}

export async function copyElementText(selector) {
    if (typeof document === "undefined" || typeof selector !== "string" || !selector.trim()) {
        return __tyrusWebErr({ code: "ERR_WEB_CLIPBOARD_INVALID_SELECTOR", message: "A non-empty element selector is required to copy text." });
    }
    let el;
    try {
        el = document.querySelector(selector);
    } catch (_) {
        return __tyrusWebErr({ code: "ERR_WEB_CLIPBOARD_INVALID_SELECTOR", message: "The element selector is not valid." });
    }
    if (!el) {
        return __tyrusWebErr({ code: "ERR_WEB_CLIPBOARD_ELEMENT_NOT_FOUND", message: "No element matches the clipboard text selector." });
    }
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return __tyrusWebErr({ code: "ERR_WEB_CLIPBOARD_SECURE_CONTEXT", message: "Clipboard access requires a secure browser context." });
    }
    if (typeof navigator === "undefined" || !navigator.clipboard || typeof navigator.clipboard.writeText !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_CLIPBOARD_WRITE_UNSUPPORTED", message: "Clipboard writing is not supported by this browser." });
    }
    try {
        await navigator.clipboard.writeText(el.textContent || "");
        return __tyrusWebOk(true);
    } catch (error) {
        return __tyrusWebErr(__tyrusClipboardError("WRITE", error));
    }
}

export function stopAllAudio() {
    const audios = new Set(__tyrus_active_audio_elements);
    if (typeof document !== "undefined" && typeof document.querySelectorAll === "function") {
        for (const audio of document.querySelectorAll("audio")) audios.add(audio);
    }
    for (const a of audios) {
        try {
            const dispose = __tyrus_audio_element_disposers.get(a);
            if (dispose) dispose();
            else { a.pause(); a.currentTime = 0; }
        } catch (e) {}
    }
    for (const oscillator of Array.from(__tyrus_active_audio_oscillators)) {
        try { oscillator.stop(); } catch (e) {}
        __tyrus_active_audio_oscillators.delete(oscillator);
    }
}

export function createSpring(initial, stiffness, damping) {
    const k = stiffness != null ? Number(stiffness) : 100;
    const c = damping != null ? Number(damping) : 10;
    let [val, setVal] = signal(Number(initial) || 0);
    let current = Number(initial) || 0;
    let target = current;
    let velocity = 0;
    let animId = null;
    let lastTime = null;

    function step(now) {
        if (!lastTime) lastTime = now;
        const dt = Math.min((now - lastTime) / 1000, 0.064);
        lastTime = now;
        const force = -k * (current - target);
        const dampingForce = -c * velocity;
        const accel = force + dampingForce;
        velocity += accel * dt;
        current += velocity * dt;
        setVal(current);
        if (Math.abs(target - current) > 0.001 || Math.abs(velocity) > 0.001) {
            if (typeof requestAnimationFrame !== "undefined") {
                animId = requestAnimationFrame(step);
            }
        } else {
            current = target;
            velocity = 0;
            setVal(current);
            animId = null;
            lastTime = null;
        }
    }

    function setTarget(t) {
        target = Number(t);
        if (!animId && typeof requestAnimationFrame !== "undefined") {
            lastTime = null;
            animId = requestAnimationFrame(step);
        }
    }

    onCleanup(() => {
        if (animId && typeof cancelAnimationFrame !== "undefined") {
            cancelAnimationFrame(animId);
        }
    });

    return [val, setTarget];
}

export function createTween(initial, durationMs, easing) {
    const dur = durationMs != null ? Number(durationMs) : 300;
    const easeType = (easing && String(easing)) || "easeOut";
    let [val, setVal] = signal(Number(initial) || 0);
    let startVal = Number(initial) || 0;
    let targetVal = startVal;
    let startTime = null;
    let animId = null;

    function ease(t) {
        if (easeType === "linear") return t;
        if (easeType === "easeIn") return t * t;
        if (easeType === "easeInOut") return t < 0.5 ? 2 * t * t : -1 + (4 - 2 * t) * t;
        if (easeType === "bounce") {
            let n1 = 7.5625, d1 = 2.75, cur = t;
            if (cur < 1 / d1) return n1 * cur * cur;
            if (cur < 2 / d1) return n1 * (cur -= 1.5 / d1) * cur + 0.75;
            if (cur < 2.5 / d1) return n1 * (cur -= 2.25 / d1) * cur + 0.9375;
            return n1 * (cur -= 2.625 / d1) * cur + 0.984375;
        }
        return t * (2 - t);
    }

    function step(now) {
        if (!startTime) startTime = now;
        const elapsed = now - startTime;
        const progress = Math.min(elapsed / dur, 1);
        const current = startVal + (targetVal - startVal) * ease(progress);
        setVal(current);
        if (progress < 1) {
            if (typeof requestAnimationFrame !== "undefined") {
                animId = requestAnimationFrame(step);
            }
        } else {
            setVal(targetVal);
            animId = null;
        }
    }

    function setTarget(t) {
        startVal = typeof val === "function" ? val() : Number(initial) || 0;
        targetVal = Number(t);
        startTime = null;
        if (animId && typeof cancelAnimationFrame !== "undefined") {
            cancelAnimationFrame(animId);
        }
        if (typeof requestAnimationFrame !== "undefined") {
            animId = requestAnimationFrame(step);
        } else {
            setVal(targetVal);
        }
    }

    onCleanup(() => {
        if (animId && typeof cancelAnimationFrame !== "undefined") {
            cancelAnimationFrame(animId);
        }
    });

    return [val, setTarget];
}

export function createDraggable(selector, onDrag) {
    if (typeof document === "undefined" || !selector || typeof onDrag !== "function") return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};
    let isDragging = false;
    let startX = 0;
    let startY = 0;

    function onPointerDown(e) {
        isDragging = true;
        startX = e.clientX;
        startY = e.clientY;
        if (typeof el.setPointerCapture === "function") {
            try { el.setPointerCapture(e.pointerId); } catch (err) {}
        }
    }

    function onPointerMove(e) {
        if (!isDragging) return;
        const dx = e.clientX - startX;
        const dy = e.clientY - startY;
        onDrag(dx, dy);
    }

    function onPointerUp(e) {
        isDragging = false;
        if (typeof el.releasePointerCapture === "function") {
            try { el.releasePointerCapture(e.pointerId); } catch (err) {}
        }
    }

    el.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("pointermove", onPointerMove);
    window.addEventListener("pointerup", onPointerUp);

    const teardown = () => {
        el.removeEventListener("pointerdown", onPointerDown);
        window.removeEventListener("pointermove", onPointerMove);
        window.removeEventListener("pointerup", onPointerUp);
    };
    onCleanup(teardown);
    return teardown;
}

export function createSwipe(selector, threshold, onSwipe) {
    if (typeof document === "undefined" || !selector || typeof onSwipe !== "function") return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};
    const limit = threshold != null ? Number(threshold) : 50;
    let touchStartX = 0;
    let touchStartY = 0;

    function onTouchStart(e) {
        const touch = e.changedTouches ? e.changedTouches[0] : e;
        touchStartX = touch.screenX;
        touchStartY = touch.screenY;
    }

    function onTouchEnd(e) {
        const touch = e.changedTouches ? e.changedTouches[0] : e;
        const diffX = touch.screenX - touchStartX;
        const diffY = touch.screenY - touchStartY;
        if (Math.abs(diffX) > Math.abs(diffY)) {
            if (Math.abs(diffX) >= limit) {
                onSwipe(diffX > 0 ? "right" : "left");
            }
        } else {
            if (Math.abs(diffY) >= limit) {
                onSwipe(diffY > 0 ? "down" : "up");
            }
        }
    }

    el.addEventListener("touchstart", onTouchStart, { passive: true });
    el.addEventListener("touchend", onTouchEnd, { passive: true });

    const teardown = () => {
        el.removeEventListener("touchstart", onTouchStart);
        el.removeEventListener("touchend", onTouchEnd);
    };
    onCleanup(teardown);
    return teardown;
}

export function createFocusTrap(selector) {
    if (typeof document === "undefined" || !selector) return () => {};
    const container = document.querySelector(selector);
    if (!container) return () => {};
    const prevActive = document.activeElement;
    const focusableSelector = "a[href], button:not([disabled]), textarea:not([disabled]), input:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex='-1'])";

    function onKeyDown(e) {
        if (e.key !== "Tab") return;
        const nodes = Array.from(container.querySelectorAll(focusableSelector));
        if (nodes.length === 0) {
            e.preventDefault();
            return;
        }
        const first = nodes[0];
        const last = nodes[nodes.length - 1];
        if (e.shiftKey) {
            if (document.activeElement === first || !container.contains(document.activeElement)) {
                last.focus();
                e.preventDefault();
            }
        } else {
            if (document.activeElement === last || !container.contains(document.activeElement)) {
                first.focus();
                e.preventDefault();
            }
        }
    }

    container.addEventListener("keydown", onKeyDown);
    const teardown = () => {
        container.removeEventListener("keydown", onKeyDown);
        if (prevActive && typeof prevActive.focus === "function") {
            try { prevActive.focus(); } catch (err) {}
        }
    };
    onCleanup(teardown);
    return teardown;
}

export function createFloating(refSelector, floatSelector, placement) {
    if (typeof document === "undefined" || !refSelector || !floatSelector) return;
    const ref = document.querySelector(refSelector);
    const float = document.querySelector(floatSelector);
    if (!ref || !float) return;
    const pos = (placement && String(placement)) || "bottom";
    const refRect = ref.getBoundingClientRect();
    const floatRect = float.getBoundingClientRect();

    float.style.position = "absolute";
    let top = 0;
    let left = 0;

    if (pos === "top") {
        top = refRect.top + window.scrollY - floatRect.height - 8;
        left = refRect.left + window.scrollX + (refRect.width - floatRect.width) / 2;
    } else if (pos === "left") {
        top = refRect.top + window.scrollY + (refRect.height - floatRect.height) / 2;
        left = refRect.left + window.scrollX - floatRect.width - 8;
    } else if (pos === "right") {
        top = refRect.top + window.scrollY + (refRect.height - floatRect.height) / 2;
        left = refRect.right + window.scrollX + 8;
    } else {
        top = refRect.bottom + window.scrollY + 8;
        left = refRect.left + window.scrollX + (refRect.width - floatRect.width) / 2;
    }

    if (top < window.scrollY) top = refRect.bottom + window.scrollY + 8;
    if (left < 0) left = 8;
    if (left + floatRect.width > window.innerWidth) left = window.innerWidth - floatRect.width - 8;

    float.style.top = `${Math.round(top)}px`;
    float.style.left = `${Math.round(left)}px`;
}

let __tyrus_orig_overflow = "";
let __tyrus_orig_pad_right = "";
export function lockScroll() {
    if (typeof document === "undefined") return;
    const scrollbarWidth = window.innerWidth - document.documentElement.clientWidth;
    __tyrus_orig_overflow = document.body.style.overflow;
    __tyrus_orig_pad_right = document.body.style.paddingRight;
    document.body.style.overflow = "hidden";
    if (scrollbarWidth > 0) {
        document.body.style.paddingRight = `${scrollbarWidth}px`;
    }
}

export function unlockScroll() {
    if (typeof document === "undefined") return;
    document.body.style.overflow = __tyrus_orig_overflow || "";
    document.body.style.paddingRight = __tyrus_orig_pad_right || "";
}

export function measureElement(selector) {
    if (typeof document === "undefined" || !selector) return "{}";
    const el = document.querySelector(selector);
    if (!el) return "{}";
    const r = el.getBoundingClientRect();
    return JSON.stringify({
        x: r.x,
        y: r.y,
        width: r.width,
        height: r.height,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
        left: r.left
    });
}

let __tyrus_analyser = null;
let __tyrus_audio_input_analyser = null;
export function getAudioFrequencyData(fftSize) {
    if (typeof window === "undefined") return "[]";
    let analyser = __tyrus_audio_input_analyser;
    if (!analyser) {
        const AudioContextClass = window.AudioContext || window.webkitAudioContext;
        if (!AudioContextClass) return "[]";
        if (!__tyrus_audio_ctx || __tyrus_audio_ctx.state === "closed") {
            try {
                __tyrus_audio_ctx = new AudioContextClass();
                __tyrus_analyser = null;
            } catch (e) {
                return "[]";
            }
        }
        try {
            if (!__tyrus_analyser) __tyrus_analyser = __tyrus_audio_ctx.createAnalyser();
        } catch (e) {
            return "[]";
        }
        analyser = __tyrus_analyser;
    }
    const rawSize = Number(fftSize);
    const requestedSize = fftSize != null && Number.isFinite(rawSize) ? Math.trunc(rawSize) : 32;
    const boundedSize = Math.max(32, Math.min(2048, requestedSize));
    try {
        analyser.fftSize = 2 ** Math.floor(Math.log2(boundedSize));
        const buffer = new Uint8Array(analyser.frequencyBinCount);
        analyser.getByteFrequencyData(buffer);
        return JSON.stringify(Array.from(buffer.slice(0, 16)));
    } catch (e) {
        return "[]";
    }
}

export function getNetworkType() {
    if (typeof navigator !== "undefined" && navigator.connection && navigator.connection.type) {
        return String(navigator.connection.type);
    }
    return "unknown";
}

export function createHistoryState(key, value) {
    if (typeof window === "undefined" || typeof history === "undefined") return;
    try {
        const state = (history.state && typeof history.state === "object") ? { ...history.state } : {};
        state[String(key)] = String(value);
        history.replaceState(state, "");
    } catch (e) {}
}

export function createPinchZoom(selector, onScale) {
    if (typeof document === "undefined" || !selector || typeof onScale !== "function") return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};
    let initialDist = 0;

    function getDistance(touches) {
        const dx = touches[0].clientX - touches[1].clientX;
        const dy = touches[0].clientY - touches[1].clientY;
        return Math.hypot(dx, dy);
    }

    function onTouchStart(e) {
        if (e.touches.length === 2) {
            initialDist = getDistance(e.touches);
        }
    }

    function onTouchMove(e) {
        if (e.touches.length === 2 && initialDist > 0) {
            const currentDist = getDistance(e.touches);
            const scale = currentDist / initialDist;
            onScale(scale);
        }
    }

    function onTouchEnd(e) {
        if (e.touches.length < 2) {
            initialDist = 0;
        }
    }

    el.addEventListener("touchstart", onTouchStart, { passive: true });
    el.addEventListener("touchmove", onTouchMove, { passive: true });
    el.addEventListener("touchend", onTouchEnd, { passive: true });

    const teardown = () => {
        el.removeEventListener("touchstart", onTouchStart);
        el.removeEventListener("touchmove", onTouchMove);
        el.removeEventListener("touchend", onTouchEnd);
    };
    onCleanup(teardown);
    return teardown;
}

export function createHotkeys(combo, handler) {
    if (typeof window === "undefined" || !combo || typeof handler !== "function") return () => {};
    const parts = String(combo).toLowerCase().split("+").map(s => s.trim());
    const hasCtrl = parts.includes("ctrl");
    const hasCmd = parts.includes("cmd") || parts.includes("meta");
    const hasAlt = parts.includes("alt");
    const hasShift = parts.includes("shift");
    const key = parts.find(p => !["ctrl", "cmd", "meta", "alt", "shift"].includes(p)) || "";

    function onKeyDown(e) {
        const ctrlMatch = hasCtrl ? (e.ctrlKey || e.metaKey) : true;
        const cmdMatch = hasCmd ? e.metaKey : true;
        const altMatch = hasAlt ? e.altKey : true;
        const shiftMatch = hasShift ? e.shiftKey : true;
        const keyMatch = !key || e.key.toLowerCase() === key;
        if (ctrlMatch && cmdMatch && altMatch && shiftMatch && keyMatch) {
            e.preventDefault();
            handler();
        }
    }

    window.addEventListener("keydown", onKeyDown);
    const teardown = () => window.removeEventListener("keydown", onKeyDown);
    onCleanup(teardown);
    return teardown;
}

export function createFps(onFps) {
    if (typeof window === "undefined" || typeof onFps !== "function") return () => {};
    let frames = 0;
    let lastTime = performance.now();
    let animId = null;

    function tick(now) {
        frames++;
        if (now >= lastTime + 1000) {
            const fps = Math.round((frames * 1000) / (now - lastTime));
            onFps(fps);
            frames = 0;
            lastTime = now;
        }
        animId = requestAnimationFrame(tick);
    }
    animId = requestAnimationFrame(tick);

    const teardown = () => {
        if (animId) cancelAnimationFrame(animId);
    };
    onCleanup(teardown);
    return teardown;
}

export function createIdleTimer(timeoutMs, onIdle, onActive) {
    if (typeof window === "undefined" || typeof onIdle !== "function") return () => {};
    const limit = timeoutMs != null ? Number(timeoutMs) : 60000;
    let timerId = null;
    let isIdle = false;

    function resetTimer() {
        if (isIdle && typeof onActive === "function") {
            isIdle = false;
            onActive();
        }
        if (timerId) clearTimeout(timerId);
        timerId = setTimeout(() => {
            isIdle = true;
            onIdle();
        }, limit);
    }

    const events = ["mousemove", "keydown", "touchstart", "scroll"];
    for (const ev of events) {
        window.addEventListener(ev, resetTimer, { passive: true });
    }
    resetTimer();

    const teardown = () => {
        if (timerId) clearTimeout(timerId);
        for (const ev of events) {
            window.removeEventListener(ev, resetTimer);
        }
    };
    onCleanup(teardown);
    return teardown;
}

export function createLongPress(selector, delayMs, onLongPress) {
    if (typeof document === "undefined" || !selector || typeof onLongPress !== "function") return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};
    const delay = delayMs != null ? Number(delayMs) : 500;
    let timerId = null;

    function startPress() {
        if (timerId) clearTimeout(timerId);
        timerId = setTimeout(() => {
            onLongPress();
        }, delay);
    }

    function cancelPress() {
        if (timerId) {
            clearTimeout(timerId);
            timerId = null;
        }
    }

    el.addEventListener("pointerdown", startPress);
    el.addEventListener("pointerup", cancelPress);
    el.addEventListener("pointerleave", cancelPress);

    const teardown = () => {
        cancelPress();
        el.removeEventListener("pointerdown", startPress);
        el.removeEventListener("pointerup", cancelPress);
        el.removeEventListener("pointerleave", cancelPress);
    };
    onCleanup(teardown);
    return teardown;
}

export function createPageLeave(onLeave) {
    if (typeof document === "undefined" || typeof onLeave !== "function") return () => {};
    function onMouseLeave(e) {
        if (e.clientY <= 0) {
            onLeave();
        }
    }
    document.addEventListener("mouseleave", onMouseLeave);
    const teardown = () => document.removeEventListener("mouseleave", onMouseLeave);
    onCleanup(teardown);
    return teardown;
}

export function createSound(freq, durationMs, waveType) {
    if (typeof window === "undefined") return;
    const AudioContextClass = window.AudioContext || window.webkitAudioContext;
    if (!AudioContextClass) return;
    try {
        if (!__tyrus_audio_ctx || __tyrus_audio_ctx.state === "closed") {
            __tyrus_audio_ctx = new AudioContextClass();
            __tyrus_analyser = null;
        }
        const ctx = __tyrus_audio_ctx;
        if (ctx.state === "suspended" && typeof ctx.resume === "function") ctx.resume().catch(() => {});
        const osc = ctx.createOscillator();
        __tyrus_track_audio_oscillator(osc);
        const gain = ctx.createGain();
        osc.type = (waveType && String(waveType)) || "sine";
        osc.frequency.setValueAtTime(Number(freq) || 440, ctx.currentTime);
        gain.gain.setValueAtTime(0.2, ctx.currentTime);
        const dur = (Number(durationMs) || 200) / 1000;
        gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + dur);
        osc.connect(gain);
        gain.connect(ctx.destination);
        osc.start();
        osc.stop(ctx.currentTime + dur);
    } catch (e) {}
}

export function isPrerender() {
    if (typeof document !== "undefined") {
        return Boolean(document.prerendering);
    }
    return false;
}

export function getPreferredLanguages() {
    if (typeof navigator !== "undefined" && Array.isArray(navigator.languages)) {
        return Array.from(navigator.languages);
    }
    return [];
}

export function createSignalHistory(initial, capacity) {
    const maxCap = capacity != null ? Math.max(2, Number(capacity)) : 50;
    let [val, setVal] = signal(initial);
    let past = [];
    let future = [];

    function set(next) {
        past.push(typeof val === "function" ? val() : initial);
        if (past.length > maxCap) past.shift();
        future = [];
        setVal(next);
    }

    function undo() {
        if (past.length === 0) return;
        future.push(typeof val === "function" ? val() : initial);
        const prev = past.pop();
        setVal(prev);
    }

    function redo() {
        if (future.length === 0) return;
        past.push(typeof val === "function" ? val() : initial);
        const next = future.pop();
        setVal(next);
    }

    function canUndo() {
        return past.length > 0;
    }

    function canRedo() {
        return future.length > 0;
    }

    return [val, set, undo, redo, canUndo, canRedo];
}

export function createTilt(selector, maxAngle) {
    if (typeof document === "undefined" || !selector) return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};
    const angle = maxAngle != null ? Number(maxAngle) : 15;
    el.style.transformStyle = "preserve-3d";
    el.style.transition = "transform 0.15s ease-out";

    function onMouseMove(e) {
        const rect = el.getBoundingClientRect();
        const x = e.clientX - rect.left;
        const y = e.clientY - rect.top;
        const centerX = rect.width / 2;
        const centerY = rect.height / 2;
        const rotateX = ((y - centerY) / centerY) * -angle;
        const rotateY = ((x - centerX) / centerX) * angle;
        el.style.transform = `perspective(800px) rotateX(${rotateX.toFixed(2)}deg) rotateY(${rotateY.toFixed(2)}deg) scale3d(1.02, 1.02, 1.02)`;
    }

    function onMouseLeave() {
        el.style.transform = "perspective(800px) rotateX(0deg) rotateY(0deg) scale3d(1, 1, 1)";
    }

    el.addEventListener("mousemove", onMouseMove);
    el.addEventListener("mouseleave", onMouseLeave);

    const teardown = () => {
        el.removeEventListener("mousemove", onMouseMove);
        el.removeEventListener("mouseleave", onMouseLeave);
        el.style.transform = "";
    };
    onCleanup(teardown);
    return teardown;
}

export function createRipple(selector, color) {
    if (typeof document === "undefined" || !selector) return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};
    const ripColor = (color && String(color)) || "rgba(255, 255, 255, 0.4)";
    el.style.position = el.style.position || "relative";
    el.style.overflow = "hidden";

    function onPointerDown(e) {
        const rect = el.getBoundingClientRect();
        const circle = document.createElement("span");
        const diameter = Math.max(rect.width, rect.height);
        const radius = diameter / 2;
        circle.style.width = circle.style.height = `${diameter}px`;
        circle.style.left = `${e.clientX - rect.left - radius}px`;
        circle.style.top = `${e.clientY - rect.top - radius}px`;
        circle.style.position = "absolute";
        circle.style.borderRadius = "50%";
        circle.style.pointerEvents = "none";
        circle.style.backgroundColor = ripColor;
        circle.style.transform = "scale(0)";
        circle.style.animation = "tyrus-ripple-effect 0.6s linear";
        el.appendChild(circle);
        setTimeout(() => circle.remove(), 600);
    }

    el.addEventListener("pointerdown", onPointerDown);
    const teardown = () => el.removeEventListener("pointerdown", onPointerDown);
    onCleanup(teardown);
    return teardown;
}

export function createAudioOscillator(freq, waveType) {
    if (typeof window === "undefined") return () => {};
    const AudioContextClass = window.AudioContext || window.webkitAudioContext;
    if (!AudioContextClass) return () => {};
    let osc = null;
    let ctx = null;
    try {
        if (!__tyrus_audio_ctx || __tyrus_audio_ctx.state === "closed") {
            __tyrus_audio_ctx = new AudioContextClass();
            __tyrus_analyser = null;
        }
        ctx = __tyrus_audio_ctx;
        if (ctx.state === "suspended" && typeof ctx.resume === "function") ctx.resume().catch(() => {});
        osc = ctx.createOscillator();
        __tyrus_track_audio_oscillator(osc);
        const gain = ctx.createGain();
        osc.type = (waveType && String(waveType)) || "sine";
        osc.frequency.setValueAtTime(Number(freq) || 440, ctx.currentTime);
        gain.gain.setValueAtTime(0.1, ctx.currentTime);
        osc.connect(gain);
        gain.connect(ctx.destination);
        osc.start();
    } catch (e) {
        return () => {};
    }

    const setFrequency = (newFreq) => {
        if (osc && ctx) {
            try {
                osc.frequency.setValueAtTime(Number(newFreq) || 440, ctx.currentTime);
            } catch (e) {}
        }
    };

    onCleanup(() => {
        try {
            if (osc) osc.stop();
            if (osc) __tyrus_active_audio_oscillators.delete(osc);
        } catch (e) {}
    });

    return setFrequency;
}

export function prefetchOnHover(selector, url, delayMs) {
    if (typeof document === "undefined" || !selector || !url) return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};
    const delay = delayMs != null ? Number(delayMs) : 150;
    let timerId = null;
    let prefetched = false;

    function prefetch() {
        if (prefetched) return;
        prefetched = true;
        const link = document.createElement("link");
        link.rel = "prefetch";
        link.href = String(url);
        document.head.appendChild(link);
    }

    function onMouseEnter() {
        timerId = setTimeout(prefetch, delay);
    }

    function onMouseLeave() {
        if (timerId) {
            clearTimeout(timerId);
            timerId = null;
        }
    }

    el.addEventListener("mouseenter", onMouseEnter);
    el.addEventListener("mouseleave", onMouseLeave);

    const teardown = () => {
        if (timerId) clearTimeout(timerId);
        el.removeEventListener("mouseenter", onMouseEnter);
        el.removeEventListener("mouseleave", onMouseLeave);
    };
    onCleanup(teardown);
    return teardown;
}

export function createInteractionTelemetry(componentName, onSample) {
    if (typeof window === "undefined" || typeof onSample !== "function") return () => {};
    const comp = String(componentName);

    function onPointerUp(e) {
        const sample = JSON.stringify({
            component: comp,
            x: e.clientX,
            y: e.clientY,
            timestamp: performance.now(),
            type: e.type
        });
        onSample(sample);
    }

    window.addEventListener("pointerup", onPointerUp, { passive: true });
    const teardown = () => window.removeEventListener("pointerup", onPointerUp);
    onCleanup(teardown);
    return teardown;
}

export function createCanvasRecorder(canvasSelector, mimeType) {
    let setupError = null;
    let canvas = null;
    if (typeof document === "undefined" || typeof MediaRecorder === "undefined") {
        setupError = { code: "ERR_WEB_CANVAS_RECORDER_UNSUPPORTED", message: "Canvas recording is unavailable in this browser." };
    } else if (typeof canvasSelector !== "string" || canvasSelector.length === 0) {
        setupError = { code: "ERR_WEB_CANVAS_RECORDER_INVALID_SELECTOR", message: "A non-empty canvas selector is required." };
    } else {
        try {
            canvas = document.querySelector(canvasSelector);
        } catch (error) {
            setupError = { code: "ERR_WEB_CANVAS_RECORDER_INVALID_SELECTOR", message: __tyrusWebErrorMessage(error) };
        }
        if (!setupError && !canvas) setupError = { code: "ERR_WEB_CANVAS_RECORDER_ELEMENT_NOT_FOUND", message: "The selector did not match a canvas element." };
        if (!setupError && typeof canvas.captureStream !== "function") setupError = { code: "ERR_WEB_CANVAS_RECORDER_UNSUPPORTED", message: "The selected canvas does not support captureStream." };
        if (!setupError && typeof MediaRecorder.isTypeSupported === "function" && mimeType && !MediaRecorder.isTypeSupported(String(mimeType))) {
            setupError = { code: "ERR_WEB_CANVAS_RECORDER_MIME_UNSUPPORTED", message: "The requested recording MIME type is not supported." };
        }
    }
    const type = (mimeType && String(mimeType)) || "video/webm";
    let stream = null;
    let recorder = null;
    let chunks = [];
    let disposed = false;
    let pendingStopResolve = null;
    let pendingStopPromise = null;
    let recordingError = null;

    const stopTracks = () => {
        if (!stream || typeof stream.getTracks !== "function") return;
        try {
            for (const track of stream.getTracks()) {
                try { track.stop(); } catch {}
            }
        } catch {}
        stream = null;
    };

    onCleanup(() => {
        if (disposed) return;
        disposed = true;
        if (recorder) {
            recorder.ondataavailable = null;
            recorder.onstop = null;
            recorder.onerror = null;
            if (recorder.state !== "inactive") {
                try { recorder.stop(); } catch {}
            }
        }
        stopTracks();
        recorder = null;
        chunks = [];
        if (pendingStopResolve) {
            pendingStopResolve(__tyrusWebErr({ code: "ERR_WEB_CANVAS_RECORDER_DISPOSED", message: "The canvas recorder owner was disposed before recording finished." }));
            pendingStopResolve = null;
            pendingStopPromise = null;
        }
    });

    return async (action) => {
        if (setupError) return __tyrusWebErr(setupError);
        if (disposed) return __tyrusWebErr({ code: "ERR_WEB_CANVAS_RECORDER_DISPOSED", message: "The canvas recorder owner has been disposed." });
        const act = String(action).toLowerCase();
        if (act === "start") {
            if (pendingStopPromise) {
                return __tyrusWebErr({ code: "ERR_WEB_CANVAS_RECORDER_ALREADY_ACTIVE", message: "Wait for the current canvas recording to finish before starting another." });
            }
            if (recorder && recorder.state !== "inactive") {
                return __tyrusWebErr({ code: "ERR_WEB_CANVAS_RECORDER_ALREADY_ACTIVE", message: "Stop the current canvas recording before starting another." });
            }
            chunks = [];
            recordingError = null;
            try {
                stream = canvas.captureStream(30);
                recorder = new MediaRecorder(stream, { mimeType: type });
                recorder.ondataavailable = (event) => {
                    if (event.data && event.data.size > 0) chunks.push(event.data);
                };
                recorder.onerror = (event) => {
                    recordingError = event && event.error || new Error("The canvas recording failed.");
                };
                recorder.start();
                return __tyrusWebOk("recording");
            } catch (error) {
                stopTracks();
                recorder = null;
                return __tyrusWebErr({ code: "ERR_WEB_CANVAS_RECORDER_START_FAILED", message: __tyrusWebErrorMessage(error) });
            }
        } else if (act === "stop") {
            if (pendingStopPromise) return pendingStopPromise;
            if (!recorder || recorder.state === "inactive") return __tyrusWebOk("");
            pendingStopPromise = new Promise((resolve) => {
                pendingStopResolve = resolve;
            });
            const stopPromise = pendingStopPromise;
            recorder.onstop = () => {
                    let result;
                    if (recordingError) {
                        result = __tyrusWebErr({ code: "ERR_WEB_CANVAS_RECORDER_STOP_FAILED", message: __tyrusWebErrorMessage(recordingError) });
                    } else {
                        try {
                            const blob = new Blob(chunks, { type });
                            result = __tyrusWebOk(URL.createObjectURL(blob));
                        } catch (error) {
                            result = __tyrusWebErr({ code: "ERR_WEB_CANVAS_RECORDER_ENCODE_FAILED", message: __tyrusWebErrorMessage(error) });
                        }
                    }
                    if (pendingStopPromise !== stopPromise) return;
                    pendingStopResolve = null;
                    pendingStopPromise = null;
                    stopTracks();
                    stream = null;
                    recorder = null;
                    chunks = [];
                    stopPromiseResolve(result);
                };
            const stopPromiseResolve = pendingStopResolve;
            recorder.onerror = (event) => {
                if (pendingStopPromise !== stopPromise) return;
                recordingError = event && event.error || new Error("The canvas recording failed.");
                pendingStopResolve = null;
                pendingStopPromise = null;
                stopTracks();
                recorder = null;
                chunks = [];
                stopPromiseResolve(__tyrusWebErr({ code: "ERR_WEB_CANVAS_RECORDER_STOP_FAILED", message: __tyrusWebErrorMessage(event && event.error || "The canvas recording failed.") }));
            };
            try {
                recorder.stop();
            } catch (error) {
                pendingStopResolve = null;
                pendingStopPromise = null;
                stopTracks();
                recorder = null;
                chunks = [];
                stopPromiseResolve(__tyrusWebErr({ code: "ERR_WEB_CANVAS_RECORDER_STOP_FAILED", message: __tyrusWebErrorMessage(error) }));
            }
            return stopPromise;
        }
        return __tyrusWebErr({ code: "ERR_WEB_CANVAS_RECORDER_INVALID_ACTION", message: "The action must be `start` or `stop`." });
    };
}

export function createAdaptiveRate(baseIntervalMs, onTick) {
    if (typeof window === "undefined" || typeof onTick !== "function") return () => {};
    let base = baseIntervalMs != null ? Number(baseIntervalMs) : 1000;
    let timerId = null;
    let active = true;

    async function tick() {
        if (!active) return;
        onTick();
        let multiplier = 1.0;
        if (typeof navigator !== "undefined" && navigator.getBattery) {
            try {
                const batt = await navigator.getBattery();
                if (!batt.charging && batt.level < 0.2) multiplier = 2.5;
            } catch (e) {}
        }
        if (active) timerId = setTimeout(tick, base * multiplier);
    }

    timerId = setTimeout(tick, base);
    const teardown = () => {
        if (!active) return;
        active = false;
        if (timerId !== null) clearTimeout(timerId);
        timerId = null;
    };
    onCleanup(teardown);
    return teardown;
}

export function isLowPowerMode() {
    if (typeof window !== "undefined") {
        const reduced = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
        return Boolean(reduced);
    }
    return false;
}

export async function cryptoHmacSha256(key, message) {
    if (typeof window === "undefined" || !window.crypto || !window.crypto.subtle || typeof window.crypto.subtle.importKey !== "function" || typeof window.crypto.subtle.sign !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_CRYPTO_UNSUPPORTED", message: "Web Crypto HMAC is not supported in this browser context." });
    }
    try {
        const enc = new TextEncoder();
        const keyData = enc.encode(String(key));
        const msgData = enc.encode(String(message));
        const cryptoKey = await window.crypto.subtle.importKey(
            "raw",
            keyData,
            { name: "HMAC", hash: { name: "SHA-256" } },
            false,
            ["sign"]
        );
        const signature = await window.crypto.subtle.sign("HMAC", cryptoKey, msgData);
        const digest = Array.from(new Uint8Array(signature))
            .map(b => b.toString(16).padStart(2, "0"))
            .join("");
        return __tyrusWebOk(digest);
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_CRYPTO_HMAC_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export function secureErase(selector) {
    if (typeof document === "undefined" || !selector) return;
    const elements = document.querySelectorAll(selector);
    for (const el of elements) {
        if ("value" in el) {
            el.value = "";
        }
        if (el.textContent) {
            el.textContent = "";
        }
    }
}

export function computeMetrics(numbersJson) {
    try {
        const nums = (typeof numbersJson === "string" ? JSON.parse(numbersJson) : numbersJson)
            .map(Number)
            .filter(Number.isFinite);
        if (!nums || nums.length === 0) return "{}";
        const n = nums.length;
        const sorted = [...nums].sort((a, b) => a - b);
        const min = sorted[0];
        const max = sorted[n - 1];
        const sum = nums.reduce((acc, v) => acc + v, 0);
        const mean = sum / n;
        const variance = nums.reduce((acc, v) => acc + Math.pow(v - mean, 2), 0) / n;
        const stdDev = Math.sqrt(variance);
        const median = n % 2 === 0 ? (sorted[n / 2 - 1] + sorted[n / 2]) / 2 : sorted[Math.floor(n / 2)];
        const percentile = (p) => sorted[Math.max(0, Math.ceil(n * p) - 1)];
        const p95 = percentile(0.95);
        const p99 = percentile(0.99);
        return JSON.stringify({ count: n, min, max, mean: Number(mean.toFixed(2)), stdDev: Number(stdDev.toFixed(2)), median, p95, p99 });
    } catch (e) {
        return "{}";
    }
}

export function createSyncedStore(key, initialJson, onSync) {
    if (typeof window === "undefined" || !key) return () => {};
    const channelName = `tyrus_synced_${key}`;
    let bc = null;
    let active = true;
    let initial = String(initialJson != null ? initialJson : "");
    try {
        if (typeof localStorage !== "undefined") {
            const stored = localStorage.getItem(String(key));
            if (stored !== null) initial = stored;
        }
    } catch (e) {}
    if (typeof BroadcastChannel !== "undefined") {
        try {
            bc = new BroadcastChannel(channelName);
            bc.onmessage = (e) => {
                if (active && e.data != null && typeof onSync === "function") {
                    onSync(String(e.data));
                }
            };
        } catch (e) {}
    }

    const onStorage = (event) => {
        if (event && event.key === String(key) && event.newValue != null && typeof onSync === "function") {
            onSync(String(event.newValue));
        }
    };
    window.addEventListener("storage", onStorage);
    if (typeof onSync === "function") onSync(initial);

    const updater = (data) => {
        if (!active) return;
        const str = String(data);
        if (typeof localStorage !== "undefined") {
            try { localStorage.setItem(key, str); } catch (e) {}
        }
        if (bc) {
            try { bc.postMessage(str); } catch (e) {}
        }
        if (typeof onSync === "function") {
            onSync(str);
        }
    };

    onCleanup(() => {
        if (!active) return;
        active = false;
        window.removeEventListener("storage", onStorage);
        if (bc) {
            try { bc.close(); } catch (e) {}
        }
    });

    return updater;
}

export function serializeSignalSnapshot() {
    const data = {};
    let idx = 0;
    for (const s of __tyrus_signal_registry) {
        try {
            data[`signal_${idx++}`] = typeof s === "function" ? s() : null;
        } catch (e) {}
    }
    return JSON.stringify(data);
}

export function restoreSignalSnapshot(snapshotJson) {
    try {
        const obj = typeof snapshotJson === "string" ? JSON.parse(snapshotJson) : snapshotJson;
        let idx = 0;
        for (const s of __tyrus_signal_registry) {
            const key = `signal_${idx++}`;
            if (key in obj && typeof s.set === "function") {
                s.set(obj[key]);
            }
        }
    } catch (e) {}
}

export function createScrollProgress(onProgress, selector) {
    if (typeof window === "undefined" || typeof onProgress !== "function") return () => {};
    const target = selector ? document.querySelector(selector) : null;

    function onScroll() {
        if (target) {
            const max = target.scrollHeight - target.clientHeight;
            const pct = max > 0 ? (target.scrollTop / max) * 100 : 0;
            onProgress(Math.min(100, Math.max(0, pct)));
        } else if (typeof document !== "undefined") {
            const docEl = document.documentElement;
            const max = docEl.scrollHeight - docEl.clientHeight;
            const pct = max > 0 ? (window.scrollY / max) * 100 : 0;
            onProgress(Math.min(100, Math.max(0, pct)));
        }
    }

    const elem = target || window;
    elem.addEventListener("scroll", onScroll, { passive: true });
    const teardown = () => elem.removeEventListener("scroll", onScroll);
    onCleanup(teardown);
    return teardown;
}

export function createMachine(configJson) {
    let cfg = {};
    try {
        cfg = typeof configJson === "string" ? JSON.parse(configJson) : configJson;
    } catch (e) {}
    const initial = cfg.initial || "idle";
    const states = cfg.states || {};
    const [state, setState] = signal(initial);

    return (event) => {
        const cur = typeof state === "function" ? state() : initial;
        const curDef = states[cur];
        if (curDef && curDef.on && curDef.on[event]) {
            const next = curDef.on[event];
            setState(next);
            return next;
        }
        return cur;
    };
}

export function createForm(initialValuesJson) {
    const copyRecord = (source) => {
        const result = Object.create(null);
        if (!source || typeof source !== "object" || Array.isArray(source)) return result;
        for (const key of Object.keys(source)) {
            if (key === "__proto__" || key === "prototype" || key === "constructor") continue;
            result[key] = source[key];
        }
        return result;
    };
    let parsed;
    try {
        parsed = typeof initialValuesJson === "string" ? JSON.parse(initialValuesJson) : initialValuesJson;
    } catch (e) {
        parsed = {};
    }
    const init = copyRecord(parsed);
    const [values, setValues] = signal(copyRecord(init));
    const [errors, setErrors] = signal(Object.create(null));
    const [touched, setTouched] = signal(Object.create(null));
    const [submitting, setSubmitting] = signal(false);

    const assignRecord = (current, update) => {
        const next = copyRecord(current);
        const patch = copyRecord(update);
        for (const key of Object.keys(patch)) next[key] = patch[key];
        return next;
    };
    const parseRecord = (json) => {
        try {
            const parsed = JSON.parse(String(json));
            return parsed && typeof parsed === "object" && !Array.isArray(parsed) ? copyRecord(parsed) : null;
        } catch (e) {
            return null;
        }
    };

    return (action, payload) => {
        const act = String(action);
        const curVals = values();
        const curErrs = errors();
        const curTouch = touched();

        if (act === "getValue") {
            return Object.prototype.hasOwnProperty.call(curVals, payload) && curVals[payload] != null ? String(curVals[payload]) : "";
        } else if (act === "setValue") {
            const pair = parseRecord(payload);
            if (pair) setValues(assignRecord(curVals, pair));
            return "";
        } else if (act === "getError") {
            return Object.prototype.hasOwnProperty.call(curErrs, payload) ? String(curErrs[payload]) : "";
        } else if (act === "setError") {
            const pair = parseRecord(payload);
            if (pair) setErrors(assignRecord(curErrs, pair));
            return "";
        } else if (act === "getTouched") {
            return Object.prototype.hasOwnProperty.call(curTouch, payload) && curTouch[payload] ? "true" : "false";
        } else if (act === "setTouched") {
            const next = assignRecord(curTouch, {});
            if (payload && payload !== "__proto__" && payload !== "prototype" && payload !== "constructor") next[payload] = true;
            setTouched(next);
            return "";
        } else if (act === "touchAll") {
            const next = assignRecord(curTouch, {});
            for (const key of Object.keys(curVals)) next[key] = true;
            setTouched(next);
            return "";
        } else if (act === "clearErrors") {
            setErrors(Object.create(null));
            return "";
        } else if (act === "setSubmitting") {
            setSubmitting(payload === "true");
            return "";
        } else if (act === "isSubmitting") {
            return submitting() ? "true" : "false";
        } else if (act === "reset") {
            setValues(copyRecord(init));
            setErrors(Object.create(null));
            setTouched(Object.create(null));
            setSubmitting(false);
            return "";
        } else if (act === "isValid") {
            const hasErr = Object.keys(curErrs).some(key => Boolean(curErrs[key]));
            return hasErr ? "false" : "true";
        } else if (act === "isDirty") {
            const dirty = JSON.stringify(curVals) !== JSON.stringify(init);
            return dirty ? "true" : "false";
        } else if (act === "getValues") {
            return JSON.stringify(curVals);
        }
        return "";
    };
}

export function createFieldValidator(ruleName, param) {
    const rule = String(ruleName);
    const hasParam = param !== undefined && param !== null && String(param).trim() !== "";
    const parsedParam = hasParam ? Number(param) : NaN;
    return (val) => {
        const str = String(val == null ? "" : val);
        if (rule === "required") {
            return str.trim().length === 0 ? "Field is required" : "";
        } else if (rule === "email") {
            const re = /^[^@\s]+@[^@\s]+\.[^@\s]+$/;
            return !re.test(str) ? "Invalid email address" : "";
        } else if (rule === "minLength") {
            const min = hasParam && Number.isFinite(parsedParam) && parsedParam >= 0 ? parsedParam : 1;
            if (hasParam && (!Number.isFinite(parsedParam) || parsedParam < 0)) return "Validation rule requires a non-negative finite number";
            return str.length < min ? `Must be at least ${min} characters` : "";
        } else if (rule === "maxLength") {
            const max = hasParam && Number.isFinite(parsedParam) && parsedParam >= 0 ? parsedParam : 100;
            if (hasParam && (!Number.isFinite(parsedParam) || parsedParam < 0)) return "Validation rule requires a non-negative finite number";
            return str.length > max ? `Must be at most ${max} characters` : "";
        } else if (rule === "min") {
            const minNum = hasParam && Number.isFinite(parsedParam) ? parsedParam : 0;
            if (hasParam && !Number.isFinite(parsedParam)) return "Validation rule requires a finite number";
            const value = Number(str);
            if (str.trim() === "" || !Number.isFinite(value)) return "Value must be a valid number";
            return value < minNum ? `Must be greater than or equal to ${minNum}` : "";
        } else if (rule === "max") {
            const maxNum = hasParam && Number.isFinite(parsedParam) ? parsedParam : 100;
            if (hasParam && !Number.isFinite(parsedParam)) return "Validation rule requires a finite number";
            const value = Number(str);
            if (str.trim() === "" || !Number.isFinite(value)) return "Value must be a valid number";
            return value > maxNum ? `Must be less than or equal to ${maxNum}` : "";
        } else if (rule === "regex" && param) {
            try {
                const re = new RegExp(param);
                return !re.test(str) ? "Value does not match pattern" : "";
            } catch (e) {
                return "";
            }
        }
        return "";
    };
}

export function createSortableList(containerSelector, onReorder) {
    if (typeof document === "undefined" || !containerSelector || typeof onReorder !== "function") return () => {};
    const container = document.querySelector(containerSelector);
    if (!container) return () => {};

    let draggedItem = null;
    let draggedIndex = -1;

    function onDragStart(e) {
        draggedItem = e.target.closest("[draggable='true']") || e.target;
        if (!draggedItem || !container.contains(draggedItem)) return;
        draggedIndex = Array.from(container.children).indexOf(draggedItem);
        if (e.dataTransfer) {
            e.dataTransfer.effectAllowed = "move";
            e.dataTransfer.setData("text/plain", String(draggedIndex));
        }
    }

    function onDragOver(e) {
        e.preventDefault();
        if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
    }

    function onDrop(e) {
        e.preventDefault();
        const target = e.target.closest("[draggable='true']") || e.target;
        if (!target || target === draggedItem || !container.contains(target)) return;
        const targetIndex = Array.from(container.children).indexOf(target);
        if (draggedIndex !== -1 && targetIndex !== -1 && draggedIndex !== targetIndex) {
            onReorder(draggedIndex, targetIndex);
        }
    }

    container.addEventListener("dragstart", onDragStart);
    container.addEventListener("dragover", onDragOver);
    container.addEventListener("drop", onDrop);

    const teardown = () => {
        container.removeEventListener("dragstart", onDragStart);
        container.removeEventListener("dragover", onDragOver);
        container.removeEventListener("drop", onDrop);
    };
    onCleanup(teardown);
    return teardown;
}

export function createKeyframeAnimation(selector, keyframesJson, optionsJson) {
    if (typeof document === "undefined" || !selector) return () => {};
    const el = document.querySelector(selector);
    if (!el || typeof el.animate !== "function") return () => {};

    let kf = [];
    let opts = { duration: 1000, fill: "forwards" };
    try {
        kf = typeof keyframesJson === "string" ? JSON.parse(keyframesJson) : keyframesJson;
        if (optionsJson) {
            const parsedOpts = typeof optionsJson === "string" ? JSON.parse(optionsJson) : optionsJson;
            opts = Object.assign(opts, parsedOpts);
        }
    } catch (e) {}

    let anim = null;
    try {
        anim = el.animate(kf, opts);
    } catch (e) {}

    const controller = (cmd) => {
        if (!anim) return;
        const c = String(cmd).toLowerCase();
        if (c === "play") anim.play();
        else if (c === "pause") anim.pause();
        else if (c === "reverse") anim.reverse();
        else if (c === "finish") anim.finish();
        else if (c === "cancel") anim.cancel();
    };

    onCleanup(() => {
        if (anim) {
            try { anim.cancel(); } catch (e) {}
        }
    });

    return controller;
}

export function createPanZoom(containerSelector, optionsJson) {
    if (typeof document === "undefined" || !containerSelector) return () => {};
    const container = document.querySelector(containerSelector);
    if (!container) return () => {};

    let scale = 1.0;
    let translateX = 0;
    let translateY = 0;
    let isPanning = false;
    let startX = 0;
    let startY = 0;

    function updateTransform() {
        container.style.transform = `translate(${translateX}px, ${translateY}px) scale(${scale})`;
        container.style.transformOrigin = "0 0";
    }

    function onPointerDown(e) {
        if (e.button !== 0) return;
        isPanning = true;
        startX = e.clientX - translateX;
        startY = e.clientY - translateY;
    }

    function onPointerMove(e) {
        if (!isPanning) return;
        translateX = e.clientX - startX;
        translateY = e.clientY - startY;
        updateTransform();
    }

    function onPointerUp() {
        isPanning = false;
    }

    function onWheel(e) {
        e.preventDefault();
        const zoomFactor = e.deltaY < 0 ? 1.1 : 0.9;
        scale = Math.min(5.0, Math.max(0.2, scale * zoomFactor));
        updateTransform();
    }

    container.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("pointermove", onPointerMove);
    window.addEventListener("pointerup", onPointerUp);
    container.addEventListener("wheel", onWheel, { passive: false });

    const teardown = () => {
        container.removeEventListener("pointerdown", onPointerDown);
        window.removeEventListener("pointermove", onPointerMove);
        window.removeEventListener("pointerup", onPointerUp);
        container.removeEventListener("wheel", onWheel);
    };
    onCleanup(teardown);
    return teardown;
}

export function createPeerConnection(configJson, onIceCandidate, onTrack) {
    let setupError;
    if (typeof window === "undefined" || typeof RTCPeerConnection === "undefined") {
        setupError = { code: "ERR_WEB_WEBRTC_UNSUPPORTED", message: "WebRTC is not supported by this browser." };
    }
    let config = { iceServers: [{ urls: "stun:stun.l.google.com:19302" }] };
    try {
        if (configJson) config = typeof configJson === "string" ? JSON.parse(configJson) : configJson;
    } catch (error) {
        setupError = { code: "ERR_WEB_WEBRTC_INVALID_CONFIG", message: __tyrusWebErrorMessage(error) };
    }
    let pc = null;
    if (!setupError) {
        try {
            pc = new RTCPeerConnection(config);
            if (typeof onIceCandidate === "function") pc.onicecandidate = (event) => {
                if (event.candidate) onIceCandidate(JSON.stringify(event.candidate));
            };
            if (typeof onTrack === "function") pc.ontrack = (event) => onTrack(event.track ? event.track.kind : "unknown");
        } catch (error) {
            setupError = { code: "ERR_WEB_WEBRTC_CREATE_FAILED", message: __tyrusWebErrorMessage(error) };
        }
    }
    const controller = async (action, payload) => {
        if (setupError) return __tyrusWebErr(setupError);
        if (!pc) return __tyrusWebErr({ code: "ERR_WEB_WEBRTC_CREATE_FAILED", message: "The peer connection is unavailable." });
        const act = String(action).toLowerCase();
        if (act === "createoffer" || act === "createanswer") {
            try {
                const description = act === "createoffer" ? await pc.createOffer() : await pc.createAnswer();
                await pc.setLocalDescription(description);
                return __tyrusWebOk(JSON.stringify(description));
            } catch (error) {
                return __tyrusWebErr({ code: act === "createoffer" ? "ERR_WEB_WEBRTC_OFFER_FAILED" : "ERR_WEB_WEBRTC_ANSWER_FAILED", message: __tyrusWebErrorMessage(error) });
            }
        }
        if (act === "setremote" || act === "addice") {
            let value;
            try {
                value = typeof payload === "string" ? JSON.parse(payload) : payload;
            } catch (error) {
                return __tyrusWebErr({ code: "ERR_WEB_WEBRTC_INVALID_PAYLOAD", message: __tyrusWebErrorMessage(error) });
            }
            try {
                if (act === "setremote") await pc.setRemoteDescription(new RTCSessionDescription(value));
                else await pc.addIceCandidate(new RTCIceCandidate(value));
                return __tyrusWebOk("ok");
            } catch (error) {
                return __tyrusWebErr({ code: act === "setremote" ? "ERR_WEB_WEBRTC_REMOTE_DESCRIPTION_FAILED" : "ERR_WEB_WEBRTC_ICE_FAILED", message: __tyrusWebErrorMessage(error) });
            }
        }
        if (act === "close") {
            try {
                pc.close();
                return __tyrusWebOk("closed");
            } catch (error) {
                return __tyrusWebErr({ code: "ERR_WEB_WEBRTC_CLOSE_FAILED", message: __tyrusWebErrorMessage(error) });
            }
        }
        return __tyrusWebErr({ code: "ERR_WEB_WEBRTC_INVALID_ACTION", message: "The WebRTC action must be createOffer, createAnswer, setRemote, addIce, or close." });
    };
    onCleanup(() => {
        if (pc) {
            try { pc.close(); } catch (error) {}
        }
    });
    return controller;
}

let __tyrus_device_heading = 0.0;
let __tyrus_device_heading_listener = null;
let __tyrus_device_heading_event = null;
const __tyrus_device_heading_owners = new Set();

export function getDeviceHeading() {
    const owner = currentOwner;
    if (typeof window !== "undefined" && owner && !owner.disposed && !__tyrus_device_heading_owners.has(owner)) {
        __tyrus_device_heading_owners.add(owner);
        if (!__tyrus_device_heading_listener) {
            try {
                __tyrus_device_heading_event = "deviceorientationabsolute" in window ? "deviceorientationabsolute" : "deviceorientation";
                __tyrus_device_heading_listener = (e) => {
                    if (e.webkitCompassHeading != null) {
                        __tyrus_device_heading = Number(e.webkitCompassHeading) || 0.0;
                    } else if (e.alpha != null) {
                        __tyrus_device_heading = 360 - (Number(e.alpha) || 0.0);
                    }
                };
                window.addEventListener(__tyrus_device_heading_event, __tyrus_device_heading_listener, { passive: true });
            } catch (e) {
                __tyrus_device_heading_listener = null;
                __tyrus_device_heading_event = null;
            }
        }
        registerOwnedCleanup(() => {
            __tyrus_device_heading_owners.delete(owner);
            if (__tyrus_device_heading_owners.size === 0 && __tyrus_device_heading_listener) {
                window.removeEventListener(__tyrus_device_heading_event, __tyrus_device_heading_listener);
                __tyrus_device_heading_listener = null;
                __tyrus_device_heading_event = null;
            }
        }, owner);
    }
    return __tyrus_device_heading;
}

export function calculateGeoDistance(lat1, lon1, lat2, lon2) {
    const R = 6371000;
    const toRad = Math.PI / 180;
    const dLat = (Number(lat2) - Number(lat1)) * toRad;
    const dLon = (Number(lon2) - Number(lon1)) * toRad;
    const a = Math.sin(dLat / 2) * Math.sin(dLat / 2) +
              Math.cos(Number(lat1) * toRad) * Math.cos(Number(lat2) * toRad) *
              Math.sin(dLon / 2) * Math.sin(dLon / 2);
    const c = 2 * Math.atan2(Math.sqrt(a), Math.sqrt(1 - a));
    return Number((R * c).toFixed(2));
}

export function createFileDropZone(selector, onFiles) {
    if (typeof document === "undefined" || !selector || typeof onFiles !== "function") return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};

    function onDragOver(e) {
        e.preventDefault();
        if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
    }

    function onDrop(e) {
        e.preventDefault();
        const files = e.dataTransfer ? e.dataTransfer.files : null;
        if (!files || files.length === 0) return;
        const list = [];
        for (let i = 0; i < files.length; i++) {
            const f = files[i];
            list.push({ name: f.name, size: f.size, type: f.type });
        }
        onFiles(JSON.stringify(list));
    }

    el.addEventListener("dragover", onDragOver);
    el.addEventListener("drop", onDrop);

    const teardown = () => {
        el.removeEventListener("dragover", onDragOver);
        el.removeEventListener("drop", onDrop);
    };
    onCleanup(teardown);
    return teardown;
}

export async function clipboardWriteBlob(blobData, mimeType) {
    if (typeof window !== "undefined" && window.isSecureContext === false) {
        return __tyrusWebErr({ code: "ERR_WEB_CLIPBOARD_SECURE_CONTEXT", message: "Clipboard access requires a secure browser context." });
    }
    if (typeof navigator === "undefined" || !navigator.clipboard || typeof navigator.clipboard.write !== "function" || typeof ClipboardItem === "undefined") {
        return __tyrusWebErr({ code: "ERR_WEB_CLIPBOARD_RICH_WRITE_UNSUPPORTED", message: "Rich clipboard writing is not supported by this browser." });
    }
    try {
        const type = String(mimeType || "text/plain");
        const blob = new Blob([blobData], { type });
        await navigator.clipboard.write([
            new ClipboardItem({ [type]: blob })
        ]);
        return __tyrusWebOk(true);
    } catch (error) {
        return __tyrusWebErr(__tyrusClipboardError("WRITE", error));
    }
}

export function takePhoto(videoSelector) {
    if (typeof document === "undefined" || !videoSelector) return "";
    const video = document.querySelector(videoSelector);
    if (!video || !video.videoWidth || !video.videoHeight) return "";
    try {
        const canvas = document.createElement("canvas");
        canvas.width = video.videoWidth;
        canvas.height = video.videoHeight;
        const ctx = canvas.getContext("2d");
        ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
        return canvas.toDataURL("image/png");
    } catch (e) {
        return "";
    }
}

const __tyrus_audio_input_levels = new Map();
export function getAudioInputVolume(meterId) {
    const meter = __tyrus_audio_input_levels.get(String(meterId || ""));
    return meter ? meter.volume : 0.0;
}

export function stopAudioInputMeter(meterId) {
    const meter = __tyrus_audio_input_levels.get(String(meterId || ""));
    if (meter && typeof meter.dispose === "function") meter.dispose();
}

export function createAudioInputMeter(meterId, onVolume, onError) {
    const key = String(meterId || "");
    const owner = currentOwner;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    const reportError = (name) => {
        if (typeof onError === "function") runWithOwner(owner, boundary, suspense, () => onError(name));
    };
    if (!key || typeof onVolume !== "function") return () => {};
    if (typeof window === "undefined" || typeof navigator === "undefined"
        || !navigator.mediaDevices || typeof navigator.mediaDevices.getUserMedia !== "function"
        || typeof window.requestAnimationFrame !== "function") {
        reportError("NotSupportedError");
        return () => {};
    }

    const AudioContextClass = window.AudioContext || window.webkitAudioContext;
    if (!AudioContextClass) {
        reportError("NotSupportedError");
        return () => {};
    }
    const previous = __tyrus_audio_input_levels.get(key);
    if (previous && previous.dispose) previous.dispose();

    let active = true;
    let frameId = 0;
    let stream;
    let source;
    let analyser;
    let context;
    let samples;
    const meter = { volume: 0.0, dispose: null };
    const close = () => {
        if (!active) return;
        active = false;
        if (frameId) window.cancelAnimationFrame(frameId);
        try { source && source.disconnect(); } catch (_) {}
        try { analyser && analyser.disconnect(); } catch (_) {}
        if (stream && typeof stream.getTracks === "function") {
            for (const track of stream.getTracks()) {
                try { track.stop(); } catch (_) {}
            }
        }
        try {
            if (context && context.state !== "closed") {
                const closing = context.close();
                if (closing && typeof closing.catch === "function") closing.catch(() => {});
            }
        } catch (_) {}
        if (__tyrus_audio_input_analyser === analyser) __tyrus_audio_input_analyser = null;
        if (__tyrus_audio_input_levels.get(key) === meter) __tyrus_audio_input_levels.delete(key);
    };
    meter.dispose = registerOwnedCleanup(close, owner);
    __tyrus_audio_input_levels.set(key, meter);

    const fail = (error) => {
        if (!active) return;
        const code = String(error && error.name ? error.name : "MediaStreamError");
        reportError(code);
        meter.dispose();
    };

    try {
        context = new AudioContextClass();
        const request = navigator.mediaDevices.getUserMedia({ audio: true });
        Promise.resolve(request).then((mediaStream) => {
            if (!active) {
                if (mediaStream && typeof mediaStream.getTracks === "function") {
                    for (const track of mediaStream.getTracks()) {
                        try { track.stop(); } catch (_) {}
                    }
                }
                return;
            }
            stream = mediaStream;
            if (!stream || typeof stream.getAudioTracks !== "function" || stream.getAudioTracks().length === 0) {
                fail({ name: "NotFoundError" });
                return;
            }
            source = context.createMediaStreamSource(stream);
            analyser = context.createAnalyser();
            analyser.fftSize = 2048;
            source.connect(analyser);
            __tyrus_audio_input_analyser = analyser;
            samples = new Float32Array(analyser.fftSize);
            if (context.state === "suspended" && typeof context.resume === "function") {
                context.resume().catch(() => {});
            }
            const sample = () => {
                if (!active) return;
                analyser.getFloatTimeDomainData(samples);
                let sumSquares = 0;
                for (const value of samples) sumSquares += value * value;
                meter.volume = Math.min(1, Math.sqrt(sumSquares / samples.length));
                runWithOwner(owner, boundary, suspense, () => onVolume(meter.volume));
                if (active) frameId = window.requestAnimationFrame(sample);
            };
            frameId = window.requestAnimationFrame(sample);
        }).catch(fail);
    } catch (error) {
        fail(error);
    }
    return meter.dispose;
}

export function isFoldableDevice() {
    if (typeof window === "undefined" || !window.matchMedia) return false;
    return window.matchMedia("(screen-spanning: single-fold-vertical)").matches ||
           window.matchMedia("(screen-spanning: single-fold-horizontal)").matches ||
           window.matchMedia("(screen-folding-posture: continuous)").matches;
}

export function isHdrSupported() {
    if (typeof window === "undefined" || !window.matchMedia) return false;
    return window.matchMedia("(dynamic-range: high)").matches;
}

export async function getDisplayRefreshRate() {
    if (typeof window === "undefined" || typeof window.requestAnimationFrame !== "function") return 60;
    return new Promise((resolve) => {
        let frames = 0;
        let startTime = performance.now();
        function loop(now) {
            frames++;
            if (now - startTime >= 500) {
                const hz = Math.round((frames * 1000) / (now - startTime));
                resolve(hz > 0 ? hz : 60);
            } else {
                requestAnimationFrame(loop);
            }
        }
        requestAnimationFrame(loop);
    });
}

const __tyrusWebImageMaxDimension = 16384;
const __tyrusWebImageMaxPixels = 64 * 1024 * 1024;
const __tyrusWebImageError = (code, message) => __tyrusWebErr({ code, message });

function __tyrusWebDecodeImage(dataUrl) {
    if (typeof document === "undefined" || typeof Image === "undefined" || typeof document.createElement !== "function") {
        return Promise.resolve(__tyrusWebImageError("ERR_WEB_IMAGE_CANVAS_UNSUPPORTED", "Image processing requires browser image and canvas support."));
    }
    return new Promise((resolve) => {
        let image;
        try {
            image = new Image();
            image.onload = () => resolve(__tyrusWebOk(image));
            image.onerror = () => resolve(__tyrusWebImageError("ERR_WEB_IMAGE_DECODE_FAILED", "The image source could not be decoded."));
            image.src = String(dataUrl);
        } catch (error) {
            resolve(__tyrusWebImageError("ERR_WEB_IMAGE_DECODE_FAILED", __tyrusWebErrorMessage(error)));
        }
    });
}

function __tyrusWebCreateImageCanvas(width, height) {
    if (!Number.isInteger(width) || !Number.isInteger(height) || width <= 0 || height <= 0 || width > __tyrusWebImageMaxDimension || height > __tyrusWebImageMaxDimension || width * height > __tyrusWebImageMaxPixels) {
        return __tyrusWebImageError("ERR_WEB_IMAGE_DIMENSIONS_INVALID", "Image dimensions exceed the supported pixel limits.");
    }
    try {
        const canvas = document.createElement("canvas");
        canvas.width = width;
        canvas.height = height;
        const context = canvas.getContext("2d");
        if (!context) return __tyrusWebImageError("ERR_WEB_IMAGE_CANVAS_CONTEXT_UNAVAILABLE", "The browser could not create a 2D canvas context.");
        return __tyrusWebOk({ canvas, context });
    } catch (error) {
        return __tyrusWebImageError("ERR_WEB_IMAGE_CANVAS_FAILED", __tyrusWebErrorMessage(error));
    }
}

export async function resizeImage(dataUrl, maxW, maxH, quality) {
    const limitW = Number(maxW);
    const limitH = Number(maxH);
    if (!Number.isInteger(limitW) || !Number.isInteger(limitH) || limitW <= 0 || limitH <= 0 || limitW > __tyrusWebImageMaxDimension || limitH > __tyrusWebImageMaxDimension || limitW * limitH > __tyrusWebImageMaxPixels) {
        return __tyrusWebImageError("ERR_WEB_IMAGE_DIMENSIONS_INVALID", "Resize bounds must be positive integers within the supported pixel limits.");
    }
    const decoded = await __tyrusWebDecodeImage(dataUrl);
    if (decoded.tag === 1) return decoded;
    const image = decoded.value;
    let width = Number(image.naturalWidth || image.width);
    let height = Number(image.naturalHeight || image.height);
    if (!Number.isInteger(width) || !Number.isInteger(height) || width <= 0 || height <= 0 || width > __tyrusWebImageMaxDimension || height > __tyrusWebImageMaxDimension || width * height > __tyrusWebImageMaxPixels) {
        return __tyrusWebImageError("ERR_WEB_IMAGE_DIMENSIONS_INVALID", "The decoded image dimensions exceed the supported pixel limits.");
    }
    if (width > limitW || height > limitH) {
        const ratio = Math.min(limitW / width, limitH / height);
        width = Math.max(1, Math.round(width * ratio));
        height = Math.max(1, Math.round(height * ratio));
    }
    const created = __tyrusWebCreateImageCanvas(width, height);
    if (created.tag === 1) return created;
    const { canvas, context } = created.value;
    try {
        context.drawImage(image, 0, 0, width, height);
    } catch (error) {
        return __tyrusWebImageError("ERR_WEB_IMAGE_TRANSFORM_FAILED", __tyrusWebErrorMessage(error));
    }
    const rawQuality = quality != null ? Number(quality) : 0.92;
    const normalizedQuality = Number.isFinite(rawQuality) ? Math.max(0, Math.min(1, rawQuality)) : 0.92;
    try {
        return __tyrusWebOk(canvas.toDataURL("image/jpeg", normalizedQuality));
    } catch (error) {
        return __tyrusWebImageError("ERR_WEB_IMAGE_ENCODE_FAILED", __tyrusWebErrorMessage(error));
    }
}

export async function cropImage(dataUrl, x, y, w, h) {
    const sourceX = Number(x);
    const sourceY = Number(y);
    const width = Number(w);
    const height = Number(h);
    if (![sourceX, sourceY, width, height].every(Number.isInteger) || sourceX < 0 || sourceY < 0 || width <= 0 || height <= 0) {
        return __tyrusWebImageError("ERR_WEB_IMAGE_DIMENSIONS_INVALID", "Crop coordinates must be non-negative integers and dimensions must be positive integers.");
    }
    const decoded = await __tyrusWebDecodeImage(dataUrl);
    if (decoded.tag === 1) return decoded;
    const image = decoded.value;
    const imageWidth = Number(image.naturalWidth || image.width);
    const imageHeight = Number(image.naturalHeight || image.height);
    if (!Number.isInteger(imageWidth) || !Number.isInteger(imageHeight) || imageWidth <= 0 || imageHeight <= 0 || imageWidth > __tyrusWebImageMaxDimension || imageHeight > __tyrusWebImageMaxDimension || imageWidth * imageHeight > __tyrusWebImageMaxPixels) {
        return __tyrusWebImageError("ERR_WEB_IMAGE_DIMENSIONS_INVALID", "The decoded image dimensions exceed the supported pixel limits.");
    }
    if (sourceX + width > imageWidth || sourceY + height > imageHeight) {
        return __tyrusWebImageError("ERR_WEB_IMAGE_CROP_OUT_OF_BOUNDS", "The crop rectangle extends beyond the decoded image.");
    }
    const created = __tyrusWebCreateImageCanvas(width, height);
    if (created.tag === 1) return created;
    const { canvas, context } = created.value;
    try {
        context.drawImage(image, sourceX, sourceY, width, height, 0, 0, width, height);
    } catch (error) {
        return __tyrusWebImageError("ERR_WEB_IMAGE_TRANSFORM_FAILED", __tyrusWebErrorMessage(error));
    }
    try {
        return __tyrusWebOk(canvas.toDataURL("image/png"));
    } catch (error) {
        return __tyrusWebImageError("ERR_WEB_IMAGE_ENCODE_FAILED", __tyrusWebErrorMessage(error));
    }
}

export function getVisualViewportHeight() {
    if (typeof window !== "undefined" && window.visualViewport) {
        return Number(window.visualViewport.height) || 0.0;
    }
    if (typeof window !== "undefined") {
        return Number(window.innerHeight) || 0.0;
    }
    return 0.0;
}

export function isVirtualKeyboardOpen() {
    if (typeof window !== "undefined" && window.visualViewport) {
        return window.visualViewport.height < window.innerHeight * 0.75;
    }
    return false;
}

export function observeElementSize(selector, onResize) {
    if (typeof document === "undefined" || !selector || typeof onResize !== "function") return () => {};
    const el = document.querySelector(selector);
    if (!el || typeof ResizeObserver === "undefined") return () => {};

    const observer = new ResizeObserver((entries) => {
        for (const entry of entries) {
            const cr = entry.contentRect;
            onResize(cr.width, cr.height);
        }
    });
    observer.observe(el);

    const teardown = () => observer.disconnect();
    onCleanup(teardown);
    return teardown;
}

export function observeElementVisibility(selector, onVisibility) {
    if (typeof document === "undefined" || !selector || typeof onVisibility !== "function") return () => {};
    const el = document.querySelector(selector);
    if (!el || typeof IntersectionObserver === "undefined") return () => {};

    const observer = new IntersectionObserver((entries) => {
        for (const entry of entries) {
            onVisibility(entry.isIntersecting);
        }
    });
    observer.observe(el);

    const teardown = () => observer.disconnect();
    onCleanup(teardown);
    return teardown;
}

export function getMemoryUsageInfo() {
    if (typeof window !== "undefined" && window.performance && window.performance.memory) {
        const mem = window.performance.memory;
        return JSON.stringify({
            usedJSHeapSize: mem.usedJSHeapSize,
            totalJSHeapSize: mem.totalJSHeapSize,
            jsHeapSizeLimit: mem.jsHeapSizeLimit
        });
    }
    return "{}";
}

export function showModalDialog(selector) {
    if (typeof document === "undefined" || !selector) return;
    const dialog = document.querySelector(selector);
    if (dialog && typeof dialog.showModal === "function") {
        dialog.showModal();
    }
}

export function closeModalDialog(selector) {
    if (typeof document === "undefined" || !selector) return;
    const dialog = document.querySelector(selector);
    if (dialog && typeof dialog.close === "function") {
        dialog.close();
    }
}

export function isModalDialogOpen(selector) {
    if (typeof document === "undefined" || !selector) return false;
    const dialog = document.querySelector(selector);
    return Boolean(dialog && dialog.open);
}

export function createVirtualList(containerSelector, totalCount, itemHeight, onRangeChange) {
    if (typeof document === "undefined" || !containerSelector || typeof onRangeChange !== "function") return () => {};
    const container = document.querySelector(containerSelector);
    if (!container) return () => {};

    const total = Math.max(0, Number(totalCount) || 0);
    const h = Math.max(1, Number(itemHeight) || 30);

    function onScroll() {
        const scrollTop = container.scrollTop;
        const vh = container.clientHeight;
        const start = Math.max(0, Math.floor(scrollTop / h) - 2);
        const visibleCount = Math.ceil(vh / h) + 4;
        const end = Math.min(total, start + visibleCount);
        onRangeChange(start, end);
    }

    container.addEventListener("scroll", onScroll, { passive: true });
    onScroll();

    const teardown = () => container.removeEventListener("scroll", onScroll);
    onCleanup(teardown);
    return teardown;
}

export function createLazyImage(selector, placeholderUrl) {
    if (typeof document === "undefined" || !selector || typeof IntersectionObserver === "undefined") return () => {};
    const images = document.querySelectorAll(selector);

    const observer = new IntersectionObserver((entries, obs) => {
        for (const entry of entries) {
            if (entry.isIntersecting) {
                const img = entry.target;
                const src = img.getAttribute("data-src");
                if (src) {
                    img.src = src;
                    img.removeAttribute("data-src");
                }
                obs.unobserve(img);
            }
        }
    });

    for (const img of images) {
        if (placeholderUrl && !img.src) img.src = placeholderUrl;
        observer.observe(img);
    }

    const teardown = () => observer.disconnect();
    onCleanup(teardown);
    return teardown;
}

export function createSkeleton(selector, animationType) {
    if (typeof document === "undefined" || !selector) return () => {};
    const els = document.querySelectorAll(selector);
    const anim = animationType || "shimmer";
    for (const el of els) {
        el.classList.add("tyrus-skeleton");
        if (anim === "pulse") el.classList.add("tyrus-skeleton-pulse");
        else el.classList.add("tyrus-skeleton-shimmer");
    }
    const teardown = () => {
        for (const el of els) {
            el.classList.remove("tyrus-skeleton", "tyrus-skeleton-pulse", "tyrus-skeleton-shimmer");
        }
    };
    onCleanup(teardown);
    return teardown;
}

export async function runWorkerTask(workerScriptUrl, payloadJson) {
    if (typeof Worker === "undefined") {
        return __tyrusWebErr({ code: "ERR_WEB_WORKER_UNSUPPORTED", message: "Web Workers are not supported by this browser." });
    }
    const owner = currentOwner;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    return new Promise((resolve) => {
        let worker;
        let settled = false;
        const dispose = registerOwnedCleanup(() => {
            if (settled) return;
            settled = true;
            try { worker?.terminate(); } catch {}
            resolve(__tyrusWebErr({ code: "ERR_WEB_WORKER_DISPOSED", message: "The owner was disposed before the worker task completed." }));
        }, owner);
        const finish = (callback) => {
            if (settled) return;
            settled = true;
            dispose();
            try { worker?.terminate(); } catch {}
            runWithOwner(owner, boundary, suspense, callback);
        };
        try {
            worker = new Worker(String(workerScriptUrl));
        } catch (error) {
            finish(() => resolve(__tyrusWebErr({ code: "ERR_WEB_WORKER_CREATE_FAILED", message: __tyrusWebErrorMessage(error) })));
            return;
        }
        try {
            worker.onmessage = (event) => finish(() => {
                if (typeof event.data === "string") {
                    resolve(__tyrusWebOk(event.data));
                    return;
                }
                try {
                    const data = JSON.stringify(event.data);
                    if (typeof data !== "string") throw new Error("The worker returned a value that cannot be serialized.");
                    resolve(__tyrusWebOk(data));
                } catch (error) {
                    resolve(__tyrusWebErr({ code: "ERR_WEB_WORKER_RESULT_SERIALIZE", message: __tyrusWebErrorMessage(error) }));
                }
            });
            worker.onerror = (error) => finish(() => resolve(__tyrusWebErr({ code: "ERR_WEB_WORKER_TASK_FAILED", message: __tyrusWebErrorMessage(error?.message || error) })));
            worker.postMessage(payloadJson);
        } catch (error) {
            finish(() => resolve(__tyrusWebErr({ code: "ERR_WEB_WORKER_TASK_FAILED", message: __tyrusWebErrorMessage(error) })));
        }
    });
}

export function createWorkerPool(workerScriptUrl, poolSize) {
    if (typeof Worker === "undefined") return async () => __tyrusWebErr({ code: "ERR_WEB_WORKER_UNSUPPORTED", message: "Web Workers are not supported by this browser." });
    const owner = currentOwner;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    const size = Math.max(1, Number(poolSize) || 4);
    const workers = [];
    const allWorkers = new Set();
    const queue = [];
    const activeTasks = new Set();
    let disposed = false;

    for (let i = 0; i < size; i++) {
        try {
            const w = new Worker(String(workerScriptUrl));
            workers.push(w);
            allWorkers.add(w);
        } catch (e) {}
    }

    function dispatchNext() {
        if (disposed || queue.length === 0 || workers.length === 0) return;
        const w = workers.pop();
        const task = queue.shift();
        task.worker = w;
        activeTasks.add(task);
        w.onmessage = (e) => {
            if (disposed) return;
            runWithOwner(owner, boundary, suspense, () => {
                activeTasks.delete(task);
                if (typeof e.data === "string") {
                    task.resolve(__tyrusWebOk(e.data));
                } else {
                    try {
                        const data = JSON.stringify(e.data);
                        if (typeof data !== "string") throw new Error("The worker returned a value that cannot be serialized.");
                        task.resolve(__tyrusWebOk(data));
                    } catch (error) {
                        task.resolve(__tyrusWebErr({ code: "ERR_WEB_WORKER_RESULT_SERIALIZE", message: __tyrusWebErrorMessage(error) }));
                    }
                }
                workers.push(w);
                dispatchNext();
            });
        };
        w.onerror = (err) => {
            if (disposed) return;
            runWithOwner(owner, boundary, suspense, () => {
                activeTasks.delete(task);
                task.resolve(__tyrusWebErr({ code: "ERR_WEB_WORKER_TASK_FAILED", message: __tyrusWebErrorMessage(err?.message || err) }));
                workers.push(w);
                dispatchNext();
            });
        };
        try {
            w.postMessage(task.payload);
        } catch (error) {
            activeTasks.delete(task);
            task.resolve(__tyrusWebErr({ code: "ERR_WEB_WORKER_TASK_FAILED", message: __tyrusWebErrorMessage(error) }));
            workers.push(w);
            dispatchNext();
        }
    }

    registerOwnedCleanup(() => {
        disposed = true;
        const error = __tyrusWebErr({ code: "ERR_WEB_WORKER_DISPOSED", message: "The owner was disposed before the worker task completed." });
        for (const task of activeTasks) task.resolve(error);
        for (const task of queue) task.resolve(error);
        activeTasks.clear();
        queue.length = 0;
        workers.length = 0;
        for (const w of allWorkers) {
            w.onmessage = null;
            w.onerror = null;
            try { w.terminate(); } catch (e) {}
        }
        allWorkers.clear();
    }, owner);

    return (payload) => {
        if (disposed || (owner && owner.disposed)) return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_WORKER_DISPOSED", message: "The worker pool owner has been disposed." }));
        if (workers.length === 0 && activeTasks.size === 0) {
            return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_WORKER_POOL_UNAVAILABLE", message: "The worker pool has no available workers." }));
        }
        return new Promise((resolve) => {
            const task = { payload, resolve };
            queue.push(task);
            dispatchNext();
        });
    };
}

export function createSpeechRecognizer(lang, onResult) {
    if (typeof window === "undefined") return () => {};
    const SpeechClass = window.SpeechRecognition || window.webkitSpeechRecognition;
    if (!SpeechClass || typeof onResult !== "function") return () => {};

    let rec = null;
    let active = true;
    try {
        rec = new SpeechClass();
        rec.continuous = true;
        rec.interimResults = true;
        rec.lang = String(lang || "en-US");
        rec.onresult = (e) => {
            if (!active) return;
            for (let i = e.resultIndex; i < e.results.length; i++) {
                const text = e.results[i][0].transcript;
                const isFinal = e.results[i].isFinal;
                onResult(text, isFinal);
            }
        };
    } catch (e) {}

    const controller = (cmd) => {
        if (!active || !rec) return;
        const c = String(cmd).toLowerCase();
        if (c === "start") try { rec.start(); } catch (e) {}
        else if (c === "stop") try { rec.stop(); } catch (e) {}
        else if (c === "abort") try { rec.abort(); } catch (e) {}
    };

    onCleanup(() => {
        active = false;
        if (rec) {
            rec.onresult = null;
            try { rec.abort(); } catch (e) {}
        }
    });

    return controller;
}

export function speakText(text, lang, pitch, rate) {
    if (typeof window === "undefined" || !window.speechSynthesis) return;
    try {
        const u = new SpeechSynthesisUtterance(String(text));
        if (lang) u.lang = String(lang);
        if (pitch != null) u.pitch = Number(pitch);
        if (rate != null) u.rate = Number(rate);
        window.speechSynthesis.speak(u);
    } catch (e) {}
}

export function createSpatialAudio(audioSelector, x, y, z) {
    if (typeof document === "undefined" || !audioSelector) return () => {};
    const audioEl = document.querySelector(audioSelector);
    if (!audioEl) return () => {};

    const AudioContextClass = window.AudioContext || window.webkitAudioContext;
    if (!AudioContextClass) return () => {};

    let panner = null;
    let ctx = null;
    try {
        ctx = new AudioContextClass();
        const source = ctx.createMediaElementSource(audioEl);
        panner = ctx.createPanner();
        panner.panningModel = "HRTF";
        panner.distanceModel = "inverse";
        panner.positionX.value = Number(x) || 0;
        panner.positionY.value = Number(y) || 0;
        panner.positionZ.value = Number(z) || 0;
        source.connect(panner);
        panner.connect(ctx.destination);
    } catch (e) {
        if (ctx) {
            try { ctx.close(); } catch (closeError) {}
        }
        return () => {};
    }

    let active = true;
    registerOwnedCleanup(() => {
        active = false;
        if (ctx) {
            try { ctx.close(); } catch (e) {}
        }
    });

    return (newX, newY, newZ) => {
        if (active && panner) {
            panner.positionX.value = Number(newX);
            panner.positionY.value = Number(newY);
            panner.positionZ.value = Number(newZ);
        }
    };
}

export function createBarcodeScanner(videoSelector, onDetected) {
    if (typeof document === "undefined" || !videoSelector || typeof onDetected !== "function") return () => {};
    const video = document.querySelector(videoSelector);
    if (!video) return () => {};

    let active = true;
    let detector = null;
    if (typeof window !== "undefined" && "BarcodeDetector" in window) {
        try {
            detector = new window.BarcodeDetector();
        } catch (e) {}
    }

    async function scan() {
        if (!active) return;
        if (detector && video.readyState >= 2) {
            try {
                const barcodes = await detector.detect(video);
                if (active) {
                    for (const bc of barcodes) {
                        onDetected(bc.rawValue);
                    }
                }
            } catch (e) {}
        }
        if (active) {
            requestAnimationFrame(scan);
        }
    }

    requestAnimationFrame(scan);
    const teardown = () => { active = false; };
    onCleanup(teardown);
    return teardown;
}

export async function extractDominantColor(dataUrl) {
    if (typeof dataUrl !== "string" || dataUrl.length === 0) {
        return __tyrusWebImageError("ERR_WEB_IMAGE_INVALID_SOURCE", "A non-empty image data URL is required.");
    }
    const decoded = await __tyrusWebDecodeImage(dataUrl);
    if (decoded.tag === 1) return decoded;
    const image = decoded.value;
    const width = Number(image.naturalWidth || image.width);
    const height = Number(image.naturalHeight || image.height);
    if (!Number.isInteger(width) || !Number.isInteger(height) || width <= 0 || height <= 0 || width > __tyrusWebImageMaxDimension || height > __tyrusWebImageMaxDimension || width * height > __tyrusWebImageMaxPixels) {
        return __tyrusWebImageError("ERR_WEB_IMAGE_DIMENSIONS_INVALID", "The decoded image dimensions exceed the supported pixel limits.");
    }
    const created = __tyrusWebCreateImageCanvas(10, 10);
    if (created.tag === 1) return created;
    const { context } = created.value;
    try {
        context.drawImage(image, 0, 0, 10, 10);
        const pixels = context.getImageData(0, 0, 10, 10).data;
        if (!pixels.length || pixels.length % 4 !== 0) {
            return __tyrusWebImageError("ERR_WEB_IMAGE_READ_FAILED", "The browser returned no readable image pixels.");
        }
        let red = 0;
        let green = 0;
        let blue = 0;
        for (let index = 0; index < pixels.length; index += 4) {
            red += pixels[index];
            green += pixels[index + 1];
            blue += pixels[index + 2];
        }
        const pixelCount = pixels.length / 4;
        const hex = "#" + [red / pixelCount, green / pixelCount, blue / pixelCount]
            .map((value) => Math.round(value).toString(16).padStart(2, "0"))
            .join("");
        return __tyrusWebOk(hex);
    } catch (error) {
        return __tyrusWebImageError("ERR_WEB_IMAGE_READ_FAILED", __tyrusWebErrorMessage(error));
    }
}

export function createGamepad(gamepadIndex) {
    const idx = gamepadIndex != null ? Number(gamepadIndex) : 0;
    return () => {
        if (typeof navigator === "undefined" || typeof navigator.getGamepads !== "function") return "{}";
        const gamepads = navigator.getGamepads();
        const gp = gamepads && gamepads[idx];
        if (!gp) return "{}";
        return JSON.stringify({
            id: gp.id,
            connected: gp.connected,
            axes: Array.from(gp.axes),
            buttons: gp.buttons.map(b => ({ pressed: b.pressed, value: b.value }))
        });
    };
}

export function vibrateDevicePattern(patternCsv) {
    if (typeof navigator === "undefined" || typeof navigator.vibrate !== "function") return false;
    try {
        const pattern = String(patternCsv).split(",").map(Number).filter(n => !isNaN(n));
        return navigator.vibrate(pattern);
    } catch (e) {
        return false;
    }
}

export function createWheelZoom(selector, onZoom) {
    if (typeof document === "undefined" || !selector || typeof onZoom !== "function") return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};

    function onWheel(e) {
        if (e.ctrlKey) {
            e.preventDefault();
            const factor = e.deltaY < 0 ? 1.05 : 0.95;
            onZoom(factor);
        }
    }

    el.addEventListener("wheel", onWheel, { passive: false });
    const teardown = () => el.removeEventListener("wheel", onWheel);
    onCleanup(teardown);
    return teardown;
}

export function createBroadcastChannel(channelName, onMessage) {
    if (typeof window === "undefined" || typeof BroadcastChannel === "undefined" || !channelName) return () => {};
    const owner = currentOwner;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    let bc = null;
    let active = true;
    try {
        bc = new BroadcastChannel(String(channelName));
        if (typeof onMessage === "function") {
            bc.onmessage = (event) => {
                if (active) runWithOwner(owner, boundary, suspense, () => onMessage(String(event.data)));
            };
        }
    } catch (e) {}

    const sender = (msg) => {
        if (active && bc) try { bc.postMessage(String(msg)); } catch (e) {}
    };

    registerOwnedCleanup(() => {
        active = false;
        if (bc) try { bc.close(); } catch (e) {}
    }, owner);

    return sender;
}

export function createSharedWorker(scriptUrl, onMessage) {
    if (typeof SharedWorker === "undefined") return () => {};
    const owner = currentOwner;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    let sw = null;
    let active = true;
    try {
        sw = new SharedWorker(String(scriptUrl));
        sw.port.start();
        if (typeof onMessage === "function") {
            sw.port.onmessage = (event) => {
                if (active) runWithOwner(owner, boundary, suspense, () => onMessage(String(event.data)));
            };
        }
    } catch (e) {}

    const sender = (msg) => {
        if (active && sw) try { sw.port.postMessage(String(msg)); } catch (e) {}
    };

    registerOwnedCleanup(() => {
        active = false;
        if (sw) try { sw.port.close(); } catch (e) {}
    }, owner);

    return sender;
}

export async function getBatteryStatus() {
    if (typeof navigator === "undefined" || typeof navigator.getBattery !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_BATTERY_UNSUPPORTED", message: "The Battery Status API is not supported by this browser." });
    }
    try {
        const b = await navigator.getBattery();
        return __tyrusWebOk(JSON.stringify({
            charging: b.charging,
            level: b.level,
            chargingTime: b.chargingTime,
            dischargingTime: b.dischargingTime
        }));
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_BATTERY_READ_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export function getEffectiveBandwidth() {
    if (typeof navigator !== "undefined" && navigator.connection && navigator.connection.downlink != null) {
        return Number(navigator.connection.downlink) || 0.0;
    }
    return 0.0;
}

export function getRoundTripTime() {
    if (typeof navigator !== "undefined" && navigator.connection && navigator.connection.rtt != null) {
        return Math.round(Number(navigator.connection.rtt)) || 0;
    }
    return 0;
}

export function createA11yAnnouncer() {
    if (typeof document === "undefined") return () => {};
    const owner = currentOwner;
    let liveRegion = document.getElementById("tyrus-a11y-live") || (__tyrus_owned_a11y_region && __tyrus_owned_a11y_region.parentNode ? __tyrus_owned_a11y_region : null);
    if (!liveRegion) {
        liveRegion = document.createElement("div");
        liveRegion.id = "tyrus-a11y-live";
        liveRegion.setAttribute("aria-live", "polite");
        liveRegion.setAttribute("aria-atomic", "true");
        liveRegion.style.position = "absolute";
        liveRegion.style.width = "1px";
        liveRegion.style.height = "1px";
        liveRegion.style.margin = "-1px";
        liveRegion.style.overflow = "hidden";
        liveRegion.style.clip = "rect(0, 0, 0, 0)";
        document.body.appendChild(liveRegion);
        __tyrus_owned_a11y_region = liveRegion;
    }
    const ownsLiveRegion = liveRegion === __tyrus_owned_a11y_region;
    if (ownsLiveRegion) __tyrus_owned_a11y_region_refs++;

    let active = true;
    const pendingAnnouncements = new Set();
    registerOwnedCleanup(() => {
        active = false;
        for (const timerId of pendingAnnouncements) window.clearTimeout(timerId);
        pendingAnnouncements.clear();
        if (ownsLiveRegion) {
            __tyrus_owned_a11y_region_refs = Math.max(0, __tyrus_owned_a11y_region_refs - 1);
            if (__tyrus_owned_a11y_region_refs === 0) {
                if (liveRegion && liveRegion.parentNode) liveRegion.parentNode.removeChild(liveRegion);
                __tyrus_owned_a11y_region = null;
            }
        }
    }, owner);

    return (message, politeness) => {
        if (!active || !liveRegion) return;
        if (politeness === "assertive") {
            liveRegion.setAttribute("aria-live", "assertive");
        } else {
            liveRegion.setAttribute("aria-live", "polite");
        }
        liveRegion.textContent = "";
        const timerId = window.setTimeout(() => {
            pendingAnnouncements.delete(timerId);
            if (active && liveRegion) liveRegion.textContent = String(message);
        }, 50);
        pendingAnnouncements.add(timerId);
    };
}

export function trapFocusWithin(selector) {
    if (typeof document === "undefined" || !selector) return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};

    const focusableSelectors = 'a[href], button, textarea, input, select, [tabindex]:not([tabindex="-1"])';

    function onKeyDown(e) {
        if (e.key !== "Tab") return;
        const focusables = Array.from(el.querySelectorAll(focusableSelectors));
        if (focusables.length === 0) return;
        const first = focusables[0];
        const last = focusables[focusables.length - 1];

        if (e.shiftKey) {
            if (document.activeElement === first) {
                last.focus();
                e.preventDefault();
            }
        } else {
            if (document.activeElement === last) {
                first.focus();
                e.preventDefault();
            }
        }
    }

    el.addEventListener("keydown", onKeyDown);
    const teardown = () => el.removeEventListener("keydown", onKeyDown);
    onCleanup(teardown);
    return teardown;
}

export function createClickRipple(selector) {
    if (typeof document === "undefined" || !selector) return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};

    el.style.position = "relative";
    el.style.overflow = "hidden";

    function onClick(e) {
        const circle = document.createElement("span");
        const diameter = Math.max(el.clientWidth, el.clientHeight);
        const radius = diameter / 2;
        const rect = el.getBoundingClientRect();
        circle.style.width = circle.style.height = `${diameter}px`;
        circle.style.left = `${e.clientX - rect.left - radius}px`;
        circle.style.top = `${e.clientY - rect.top - radius}px`;
        circle.classList.add("tyrus-ripple-effect");
        circle.style.position = "absolute";
        circle.style.borderRadius = "50%";
        circle.style.transform = "scale(0)";
        circle.style.animation = "tyrusRipple 600ms linear";
        circle.style.backgroundColor = "rgba(255, 255, 255, 0.4)";
        circle.style.pointerEvents = "none";

        const existing = el.querySelector(".tyrus-ripple-effect");
        if (existing) existing.remove();
        el.appendChild(circle);
        setTimeout(() => circle.remove(), 600);
    }

    el.addEventListener("pointerdown", onClick);
    const teardown = () => el.removeEventListener("pointerdown", onClick);
    onCleanup(teardown);
    return teardown;
}

export function supportsCssSelector(selector) {
    if (typeof CSS !== "undefined" && typeof CSS.supports === "function") {
        try {
            return CSS.supports(`selector(${selector})`);
        } catch (e) {
            return false;
        }
    }
    return false;
}

export function getScrollbarWidth() {
    if (typeof document === "undefined") return 0.0;
    const outer = document.createElement("div");
    outer.style.visibility = "hidden";
    outer.style.overflow = "scroll";
    document.body.appendChild(outer);
    const inner = document.createElement("div");
    outer.appendChild(inner);
    const width = outer.offsetWidth - inner.offsetWidth;
    outer.remove();
    return Number(width) || 0.0;
}

export function scrollIntoViewSmooth(selector, block) {
    if (typeof document === "undefined" || !selector) return;
    const el = document.querySelector(selector);
    if (el && typeof el.scrollIntoView === "function") {
        el.scrollIntoView({
            behavior: "smooth",
            block: block ? String(block) : "start"
        });
    }
}

export function createScrollSpy(headingsSelector, onActive) {
    if (typeof document === "undefined" || !headingsSelector || typeof onActive !== "function") return () => {};
    const headings = Array.from(document.querySelectorAll(headingsSelector));
    if (headings.length === 0) return () => {};

    const observer = new IntersectionObserver((entries) => {
        for (const entry of entries) {
            if (entry.isIntersecting && entry.target.id) {
                onActive(entry.target.id);
            }
        }
    }, { rootMargin: "0px 0px -70% 0px" });

    for (const h of headings) {
        observer.observe(h);
    }

    const teardown = () => observer.disconnect();
    onCleanup(teardown);
    return teardown;
}

export function createVirtualScrollWindow(totalCount, itemHeight, viewportHeight, scrollTop) {
    const total = Math.max(0, Number(totalCount) || 0);
    const itemH = Math.max(1, Number(itemHeight) || 1);
    const viewH = Math.max(0, Number(viewportHeight) || 0);
    const scroll = Math.max(0, Number(scrollTop) || 0);
    const startIndex = Math.max(0, Math.floor(scroll / itemH));
    const visibleCount = Math.ceil(viewH / itemH) + 2;
    const endIndex = Math.min(total, startIndex + visibleCount);
    const offsetY = startIndex * itemH;
    const totalHeight = total * itemH;
    return JSON.stringify({ startIndex, endIndex, offsetY, totalHeight });
}

export function createMediaQueryList(query, onChange) {
    if (typeof window === "undefined" || !window.matchMedia || !query || typeof onChange !== "function") return () => {};
    const mql = window.matchMedia(String(query));
    onChange(Boolean(mql.matches));
    const listener = (e) => onChange(Boolean(e.matches));
    if (typeof mql.addEventListener === "function") {
        mql.addEventListener("change", listener);
    } else if (typeof mql.addListener === "function") {
        mql.addListener(listener);
    }
    const teardown = () => {
        if (typeof mql.removeEventListener === "function") {
            mql.removeEventListener("change", listener);
        } else if (typeof mql.removeListener === "function") {
            mql.removeListener(listener);
        }
    };
    onCleanup(teardown);
    return teardown;
}

export async function createEyeDropperPicker() {
    if (typeof window === "undefined" || !window.EyeDropper) {
        return __tyrusWebErr({ code: "ERR_WEB_EYEDROPPER_UNSUPPORTED", message: "The EyeDropper API is not supported by this browser." });
    }
    if (window.isSecureContext === false) {
        return __tyrusWebErr({ code: "ERR_WEB_EYEDROPPER_SECURE_CONTEXT", message: "The EyeDropper API requires a secure browser context." });
    }
    try {
        const eyeDropper = new window.EyeDropper();
        const result = await eyeDropper.open();
        if (!result || typeof result.sRGBHex !== "string") {
            return __tyrusWebErr({ code: "ERR_WEB_EYEDROPPER_FAILED", message: "The EyeDropper API returned no color." });
        }
        return __tyrusWebOk(String(result.sRGBHex));
    } catch (error) {
        const code = __tyrusWebErrorCode(error, "ERR_WEB_EYEDROPPER_FAILED", "ERR_WEB_EYEDROPPER_ABORTED");
        return __tyrusWebErr({ code, message: __tyrusWebErrorMessage(error) });
    }
}

export function isEyeDropperAvailable() {
    return typeof window !== "undefined" && Boolean(window.EyeDropper);
}

export function createAudioVisualizer(audioSelector, canvasSelector, mode) {
    if (typeof document === "undefined" || !audioSelector || !canvasSelector) return () => {};
    const audioEl = document.querySelector(audioSelector);
    const canvasEl = document.querySelector(canvasSelector);
    if (!audioEl || !canvasEl) return () => {};
    const ctx = canvasEl.getContext("2d");
    if (!ctx) return () => {};
    const AudioCtx = window.AudioContext || window.webkitAudioContext;
    if (!AudioCtx) return () => {};
    const actx = new AudioCtx();
    const analyser = actx.createAnalyser();
    analyser.fftSize = 64;
    let source;
    try {
        source = actx.createMediaElementSource(audioEl);
        source.connect(analyser);
        analyser.connect(actx.destination);
    } catch {
        return () => {};
    }
    const bufferLength = analyser.frequencyBinCount;
    const dataArray = new Uint8Array(bufferLength);
    let animId = 0;
    const render = () => {
        animId = requestAnimationFrame(render);
        analyser.getByteFrequencyData(dataArray);
        ctx.clearRect(0, 0, canvasEl.width, canvasEl.height);
        const barWidth = (canvasEl.width / bufferLength) * 2.5;
        let x = 0;
        for (let i = 0; i < bufferLength; i++) {
            const barHeight = (dataArray[i] / 255) * canvasEl.height;
            ctx.fillStyle = mode === "line" ? "#10b981" : "#6366f1";
            ctx.fillRect(x, canvasEl.height - barHeight, barWidth, barHeight);
            x += barWidth + 1;
        }
    };
    render();
    const teardown = () => {
        cancelAnimationFrame(animId);
        try { actx.close(); } catch {}
    };
    onCleanup(teardown);
    return teardown;
}

export async function captureElementScreenshot(selector) {
    if (typeof document === "undefined") {
        return __tyrusWebErr({ code: "ERR_WEB_SCREENSHOT_UNSUPPORTED", message: "Element screenshots require browser DOM support." });
    }
    if (typeof selector !== "string" || !selector.trim()) {
        return __tyrusWebErr({ code: "ERR_WEB_SCREENSHOT_INVALID_SELECTOR", message: "A non-empty CSS selector is required." });
    }
    try {
        let el;
        try {
            el = document.querySelector(selector);
        } catch (error) {
            return __tyrusWebErr({ code: "ERR_WEB_SCREENSHOT_INVALID_SELECTOR", message: __tyrusWebErrorMessage(error) });
        }
        if (!el) return __tyrusWebErr({ code: "ERR_WEB_SCREENSHOT_TARGET_NOT_FOUND", message: "No element matched the screenshot selector." });
        if (typeof Image === "undefined" || typeof XMLSerializer === "undefined" || typeof document.createElement !== "function") {
            return __tyrusWebErr({ code: "ERR_WEB_SCREENSHOT_UNSUPPORTED", message: "The browser does not support the APIs required for element screenshots." });
        }
        const rect = el.getBoundingClientRect();
        const width = Math.max(1, Math.round(rect.width));
        const height = Math.max(1, Math.round(rect.height));
        if (!Number.isFinite(rect.width) || !Number.isFinite(rect.height) || rect.width <= 0 || rect.height <= 0 || !Number.isSafeInteger(width) || !Number.isSafeInteger(height) || width > 16384 || height > 16384 || width * height > 64 * 1024 * 1024) {
            return __tyrusWebErr({ code: "ERR_WEB_SCREENSHOT_DIMENSIONS_INVALID", message: "Screenshot dimensions exceed the supported pixel limits." });
        }
        const canvas = document.createElement("canvas");
        canvas.width = width;
        canvas.height = height;
        const ctx = canvas.getContext("2d");
        if (!ctx) return __tyrusWebErr({ code: "ERR_WEB_SCREENSHOT_CANVAS_UNAVAILABLE", message: "The browser could not create a 2D canvas context." });
        const clone = el.cloneNode(true);
        const xml = new XMLSerializer().serializeToString(clone);
        const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${canvas.width}" height="${canvas.height}"><foreignObject width="100%" height="100%">${xml}</foreignObject></svg>`;
        const img = new Image();
        return await new Promise((resolve) => {
            img.onload = () => {
                try {
                    ctx.drawImage(img, 0, 0);
                    resolve(__tyrusWebOk(canvas.toDataURL("image/png")));
                } catch (error) {
                    resolve(__tyrusWebErr({ code: "ERR_WEB_SCREENSHOT_RENDER_FAILED", message: __tyrusWebErrorMessage(error) }));
                }
            };
            img.onerror = () => resolve(__tyrusWebErr({ code: "ERR_WEB_SCREENSHOT_RENDER_FAILED", message: "The browser could not render the selected element." }));
            try {
                img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg);
            } catch (error) {
                resolve(__tyrusWebErr({ code: "ERR_WEB_SCREENSHOT_RENDER_FAILED", message: __tyrusWebErrorMessage(error) }));
            }
        });
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_SCREENSHOT_RENDER_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

let __tyrus_screen_wake_sentinel = null;
export async function keepScreenAwake(enable) {
    if (typeof navigator === "undefined" || !("wakeLock" in navigator)) return __tyrusWebErr({ code: "ERR_WEB_WAKE_LOCK_UNSUPPORTED", message: "Screen Wake Lock is not supported by this browser." });
    if (typeof window !== "undefined" && window.isSecureContext === false) return __tyrusWebErr({ code: "ERR_WEB_WAKE_LOCK_SECURE_CONTEXT", message: "Screen Wake Lock requires a secure context." });
    try {
        if (enable) {
            if (!__tyrus_screen_wake_sentinel) __tyrus_screen_wake_sentinel = await navigator.wakeLock.request("screen");
            return __tyrusWebOk(true);
        }
        if (__tyrus_screen_wake_sentinel) {
            await __tyrus_screen_wake_sentinel.release();
            __tyrus_screen_wake_sentinel = null;
        }
        return __tyrusWebOk(false);
    } catch (error) {
        return __tyrusWebErr({ code: enable ? "ERR_WEB_WAKE_LOCK_REQUEST_FAILED" : "ERR_WEB_WAKE_LOCK_RELEASE_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export function isScreenWakeLockSupported() {
    return typeof navigator !== "undefined" && "wakeLock" in navigator;
}

export function sendBeaconData(url, payload) {
    if (typeof navigator === "undefined" || !navigator.sendBeacon || !url) return false;
    try {
        return Boolean(navigator.sendBeacon(String(url), String(payload || "")));
    } catch (_) {
        return false;
    }
}

export async function createSystemNotification(title, body, iconUrl) {
    if (typeof window === "undefined" || !("Notification" in window)) return __tyrusWebErr({ code: "ERR_WEB_NOTIFICATION_UNSUPPORTED", message: "Notifications are not supported by this browser." });
    if (!title) return __tyrusWebErr({ code: "ERR_WEB_NOTIFICATION_INVALID_TITLE", message: "A non-empty notification title is required." });
    try {
        let permission = Notification.permission;
        if (permission === "default") permission = await Notification.requestPermission();
        if (permission !== "granted") return __tyrusWebErr({ code: "ERR_WEB_NOTIFICATION_PERMISSION_DENIED", message: "The browser did not grant notification permission." });
        new Notification(String(title), { body: body ? String(body) : undefined, icon: iconUrl ? String(iconUrl) : undefined });
        return __tyrusWebOk(true);
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_NOTIFICATION_REQUEST_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export async function createWebShareTarget(title, text, url) {
    if (typeof navigator === "undefined" || !navigator.share) return __tyrusWebErr({ code: "ERR_WEB_SHARE_UNSUPPORTED", message: "Web Share is not supported by this browser." });
    try {
        await navigator.share({ title: title ? String(title) : undefined, text: text ? String(text) : undefined, url: url ? String(url) : undefined });
        return __tyrusWebOk(true);
    } catch (error) {
        return __tyrusWebErr({ code: error?.name === "AbortError" ? "ERR_WEB_SHARE_ABORTED" : "ERR_WEB_SHARE_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export function isWebShareSupported() {
    return typeof navigator !== "undefined" && Boolean(navigator.share);
}

export function setDocumentCssVariable(name, value, selector) {
    if (typeof document === "undefined" || !name) return;
    const target = selector ? document.querySelector(selector) : document.documentElement;
    if (target && target.style) {
        const varName = name.startsWith("--") ? name : "--" + name;
        target.style.setProperty(varName, String(value ?? ""));
    }
}

export function createDebounceDispatcher(delayMs, onTrigger) {
    if (typeof onTrigger !== "function") return () => {};
    let timer = 0;
    const ms = Math.max(0, Number(delayMs) || 0);
    const dispatcher = (arg) => {
        clearTimeout(timer);
        timer = setTimeout(() => onTrigger(String(arg ?? "")), ms);
    };
    onCleanup(() => clearTimeout(timer));
    return dispatcher;
}

export function createThrottleDispatcher(intervalMs, onTrigger) {
    if (typeof onTrigger !== "function") return () => {};
    let lastTime = 0;
    let timer = 0;
    const interval = Math.max(0, Number(intervalMs) || 0);
    const dispatcher = (arg) => {
        const now = Date.now();
        const remaining = interval - (now - lastTime);
        if (remaining <= 0) {
            clearTimeout(timer);
            lastTime = now;
            onTrigger(String(arg ?? ""));
        } else {
            clearTimeout(timer);
            timer = setTimeout(() => {
                lastTime = Date.now();
                onTrigger(String(arg ?? ""));
            }, remaining);
        }
    };
    onCleanup(() => clearTimeout(timer));
    return dispatcher;
}

export function createWebSocketClient(url, onOpen, onMessage, onClose) {
    if (typeof WebSocket === "undefined" || !url) return () => {};
    const owner = currentOwner;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    let active = true;
    let ws = null;
    try {
        ws = new WebSocket(String(url));
        if (typeof onOpen === "function") ws.onopen = () => {
            if (active) runWithOwner(owner, boundary, suspense, () => onOpen());
        };
        if (typeof onMessage === "function") ws.onmessage = (event) => {
            if (active) runWithOwner(owner, boundary, suspense, () => onMessage(String(event.data)));
        };
        if (typeof onClose === "function") ws.onclose = () => {
            if (active) runWithOwner(owner, boundary, suspense, () => onClose());
        };
    } catch {
        return () => {};
    }
    const send = (msg) => {
        if (active && ws && ws.readyState === WebSocket.OPEN) {
            ws.send(String(msg ?? ""));
        }
    };
    registerOwnedCleanup(() => {
        active = false;
        if (ws) {
            try { ws.close(); } catch {}
        }
    }, owner);
    return send;
}

export function isTouchScreenDevice() {
    if (typeof navigator === "undefined") return false;
    return Boolean(navigator.maxTouchPoints && navigator.maxTouchPoints > 0);
}

export function createIndexedDbClient(dbName, storeName) {
    if (typeof indexedDB === "undefined") {
        return async () => __tyrusWebErr({ code: "ERR_WEB_INDEXEDDB_UNSUPPORTED", message: "IndexedDB is not supported by this browser." });
    }
    if (typeof dbName !== "string" || !dbName.trim() || typeof storeName !== "string" || !storeName.trim()) {
        return async () => __tyrusWebErr({ code: "ERR_WEB_INDEXEDDB_INVALID_CONFIG", message: "Database and object store names must be non-empty strings." });
    }
    const openDatabase = (version) => new Promise((resolve, reject) => {
        const req = version === undefined ? indexedDB.open(dbName) : indexedDB.open(dbName, version);
        req.onupgradeneeded = () => {
            const db = req.result;
            if (!db.objectStoreNames.contains(storeName)) db.createObjectStore(storeName);
        };
        req.onsuccess = () => resolve(req.result);
        req.onerror = () => reject(req.error);
    });
    const openDb = async () => {
        for (let attempt = 0; attempt < 3; attempt++) {
            const db = await openDatabase();
            if (db.objectStoreNames.contains(storeName)) return db;
            const nextVersion = db.version + 1;
            db.close();
            try {
                return await openDatabase(nextVersion);
            } catch (error) {
                if (error?.name !== "VersionError" || attempt === 2) throw error;
            }
        }
        throw new Error("The IndexedDB object store could not be created after concurrent upgrades.");
    };

    return async (action, key, value) => {
        if (!["get", "set", "delete", "clear"].includes(action)) {
            return __tyrusWebErr({ code: "ERR_WEB_INDEXEDDB_INVALID_ACTION", message: "The IndexedDB action must be get, set, delete, or clear." });
        }
        let db;
        try {
            db = await openDb();
        } catch (error) {
            try { db?.close(); } catch (_) {}
            return __tyrusWebErr({ code: "ERR_WEB_INDEXEDDB_OPEN_FAILED", message: __tyrusWebErrorMessage(error) });
        }
        let tx;
        let store;
        try {
            tx = db.transaction(storeName, action === "get" ? "readonly" : "readwrite");
            store = tx.objectStore(storeName);
        } catch (error) {
            try { db.close(); } catch (_) {}
            return __tyrusWebErr({ code: "ERR_WEB_INDEXEDDB_TRANSACTION_FAILED", message: __tyrusWebErrorMessage(error) });
        }
        return new Promise((resolve) => {
            let result = "";
            let settled = false;
            const finish = (value) => {
                if (settled) return;
                settled = true;
                try { db.close(); } catch (_) {}
                resolve(value);
            };
            const transactionError = () => __tyrusWebErr({ code: "ERR_WEB_INDEXEDDB_TRANSACTION_FAILED", message: __tyrusWebErrorMessage(tx.error || "The IndexedDB transaction failed.") });
            tx.oncomplete = () => finish(__tyrusWebOk(result));
            tx.onerror = () => finish(transactionError());
            tx.onabort = () => finish(transactionError());
            try {
                let req;
                if (action === "get") {
                    req = store.get(String(key || ""));
                    req.onsuccess = () => { result = req.result != null ? String(req.result) : ""; };
                } else if (action === "set") {
                    req = store.put(String(value ?? ""), String(key || ""));
                    req.onsuccess = () => { result = "ok"; };
                } else if (action === "delete") {
                    req = store.delete(String(key || ""));
                    req.onsuccess = () => { result = "ok"; };
                } else {
                    req = store.clear();
                    req.onsuccess = () => { result = "ok"; };
                }
                req.onerror = () => finish(transactionError());
            } catch (error) {
                finish(__tyrusWebErr({ code: "ERR_WEB_INDEXEDDB_TRANSACTION_FAILED", message: __tyrusWebErrorMessage(error) }));
            }
        });
    };
}

export function createPointerLock(selector, onMove) {
    if (typeof document === "undefined" || !selector || typeof onMove !== "function") return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};
    const handleMove = (e) => {
        if (document.pointerLockElement === el) {
            onMove(Number(e.movementX) || 0, Number(e.movementY) || 0);
        }
    };
    const handleClick = () => {
        if (typeof el.requestPointerLock === "function") {
            el.requestPointerLock();
        }
    };
    el.addEventListener("click", handleClick);
    document.addEventListener("mousemove", handleMove);
    const teardown = () => {
        el.removeEventListener("click", handleClick);
        document.removeEventListener("mousemove", handleMove);
        if (document.pointerLockElement === el && typeof document.exitPointerLock === "function") {
            document.exitPointerLock();
        }
    };
    onCleanup(teardown);
    return teardown;
}

export function isPointerLockActive() {
    return typeof document !== "undefined" && Boolean(document.pointerLockElement);
}

export function createIdleCallback(onIdle, timeoutMs) {
    if (typeof window === "undefined" || typeof onIdle !== "function") return () => {};
    let handle = 0;
    const opts = timeoutMs ? { timeout: Number(timeoutMs) } : undefined;
    if (typeof window.requestIdleCallback === "function") {
        handle = window.requestIdleCallback((deadline) => {
            onIdle(deadline ? deadline.timeRemaining() : 0);
        }, opts);
    } else {
        handle = setTimeout(() => onIdle(16.0), 16);
    }
    const teardown = () => {
        if (typeof window.cancelIdleCallback === "function") {
            window.cancelIdleCallback(handle);
        } else {
            clearTimeout(handle);
        }
    };
    onCleanup(teardown);
    return teardown;
}

export function createNetworkBandwidthSampler(onSample) {
    if (typeof navigator === "undefined" || typeof onSample !== "function") return () => {};
    const conn = navigator.connection || navigator.mozConnection || navigator.webkitConnection;
    if (!conn) return () => {};
    const handler = () => {
        onSample(Number(conn.downlink) || 0.0);
    };
    handler();
    if (typeof conn.addEventListener === "function") {
        conn.addEventListener("change", handler);
    }
    const teardown = () => {
        if (typeof conn.removeEventListener === "function") {
            conn.removeEventListener("change", handler);
        }
    };
    onCleanup(teardown);
    return teardown;
}

export function createUrlSearchParams(queryString) {
    const params = new URLSearchParams(String(queryString || ""));
    return (action, key, value) => {
        if (action === "get") return params.get(String(key || "")) || "";
        if (action === "set") { params.set(String(key || ""), String(value ?? "")); return params.toString(); }
        if (action === "has") return params.has(String(key || "")) ? "true" : "false";
        if (action === "delete") { params.delete(String(key || "")); return params.toString(); }
        return params.toString();
    };
}

export function createScrollToOffset(selector, top, left, smooth) {
    if (typeof document === "undefined" || !selector) return;
    const el = document.querySelector(selector);
    if (el && typeof el.scrollTo === "function") {
        el.scrollTo({
            top: Number(top) || 0,
            left: Number(left) || 0,
            behavior: smooth ? "smooth" : "auto"
        });
    }
}

export function createHighlightSearch(selector, term, highlightClass) {
    if (typeof document === "undefined" || !selector || !term) return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};
    const origHtml = el.innerHTML;
    const cls = highlightClass ? String(highlightClass) : "tyrus-search-highlight";
    const escaped = String(term).replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    const regex = new RegExp(`(${escaped})`, "gi");
    el.innerHTML = origHtml.replace(regex, `<mark class="${cls}">$1</mark>`);
    const teardown = () => {
        if (el) el.innerHTML = origHtml;
    };
    onCleanup(teardown);
    return teardown;
}

export function createIntersectionObserverRatio(selector, onRatio) {
    if (typeof document === "undefined" || !selector || typeof onRatio !== "function") return () => {};
    const el = document.querySelector(selector);
    if (!el || typeof IntersectionObserver === "undefined") return () => {};
    const thresholds = [];
    for (let i = 0; i <= 100; i += 2) thresholds.push(i / 100);
    const observer = new IntersectionObserver((entries) => {
        for (const entry of entries) {
            onRatio(Number(entry.intersectionRatio) || 0.0);
        }
    }, { threshold: thresholds });
    observer.observe(el);
    const teardown = () => observer.disconnect();
    onCleanup(teardown);
    return teardown;
}

export function createClipboardListener(onPaste) {
    if (typeof window === "undefined" || typeof onPaste !== "function") return () => {};
    const handler = (e) => {
        const text = e.clipboardData ? e.clipboardData.getData("text/plain") : "";
        onPaste(String(text || ""));
    };
    window.addEventListener("paste", handler);
    const teardown = () => window.removeEventListener("paste", handler);
    onCleanup(teardown);
    return teardown;
}

export function createFileDropReader(selector, onRead) {
    if (typeof document === "undefined" || !selector || typeof onRead !== "function") return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};
    const onOver = (e) => e.preventDefault();
    const onDrop = (e) => {
        e.preventDefault();
        const files = e.dataTransfer ? e.dataTransfer.files : [];
        for (let i = 0; i < files.length; i++) {
            const file = files[i];
            const reader = new FileReader();
            reader.onload = (ev) => {
                const content = ev.target && ev.target.result ? String(ev.target.result) : "";
                onRead(String(file.name), content);
            };
            reader.readAsText(file);
        }
    };
    el.addEventListener("dragover", onOver);
    el.addEventListener("drop", onDrop);
    const teardown = () => {
        el.removeEventListener("dragover", onOver);
        el.removeEventListener("drop", onDrop);
    };
    onCleanup(teardown);
    return teardown;
}

export function createBeforeUnloadPrompt(message, isDirty) {
    if (typeof window === "undefined" || typeof isDirty !== "function") return () => {};
    const handler = (e) => {
        if (Boolean(isDirty())) {
            e.preventDefault();
            e.returnValue = String(message || "");
            return String(message || "");
        }
    };
    window.addEventListener("beforeunload", handler);
    const teardown = () => window.removeEventListener("beforeunload", handler);
    onCleanup(teardown);
    return teardown;
}

export function isOnlineConnection() {
    return typeof navigator !== "undefined" && Boolean(navigator.onLine);
}

export async function createFontLoader(fontFamily, fontUrl) {
    if (typeof document === "undefined" || !document.fonts) return __tyrusWebErr({ code: "ERR_WEB_FONT_UNSUPPORTED", message: "The browser Font Loading API is not supported." });
    if (!fontFamily || !fontUrl) return __tyrusWebErr({ code: "ERR_WEB_FONT_INVALID_INPUT", message: "A font family and URL are required." });
    try {
        const font = new FontFace(String(fontFamily), `url(${fontUrl})`);
        const loaded = await font.load();
        document.fonts.add(loaded);
        return __tyrusWebOk(true);
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_FONT_LOAD_FAILED", message: __tyrusWebErrorMessage(error) });
    }
}

export function isFontAvailable(fontFamily) {
    if (typeof document === "undefined" || !document.fonts || !fontFamily) return false;
    try {
        return Boolean(document.fonts.check(`16px "${fontFamily}"`));
    } catch {
        return false;
    }
}

export function createCookieStore(cookieName) {
    const name = String(cookieName || "");
    const encodedName = encodeURIComponent(name);
    return (action, value, maxAgeSecs) => {
        if (typeof document === "undefined") return "";
        if (action === "get") {
            const prefix = `${encodedName}=`;
            for (const part of document.cookie.split(";")) {
                const entry = part.trim();
                if (!entry.startsWith(prefix)) continue;
                try {
                    return decodeURIComponent(entry.slice(prefix.length));
                } catch (_) {
                    return "";
                }
            }
            return "";
        }
        if (action === "has") {
            const prefix = `${encodedName}=`;
            return document.cookie.split(";").some((part) => part.trim().startsWith(prefix)) ? "true" : "false";
        }
        if (action === "set") {
            const age = maxAgeSecs != null ? `; max-age=${Number(maxAgeSecs)}` : "";
            document.cookie = `${encodedName}=${encodeURIComponent(String(value ?? ""))}; path=/; SameSite=Lax${age}`;
            return String(value ?? "");
        }
        if (action === "delete") {
            document.cookie = `${encodedName}=; path=/; max-age=0`;
            return "";
        }
        return "";
    };
}

export function createDomMutationWatcher(selector, onMutation) {
    if (typeof document === "undefined" || !selector || typeof onMutation !== "function") return () => {};
    const el = document.querySelector(selector);
    if (!el || typeof MutationObserver === "undefined") return () => {};
    const owner = currentOwner;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    let active = true;
    const observer = new MutationObserver((mutations) => {
        if (!active) return;
        runWithOwner(owner, boundary, suspense, () => {
            let count = 0;
            for (const m of mutations) {
                count += m.addedNodes.length + m.removedNodes.length;
            }
            onMutation(count);
        });
    });
    observer.observe(el, { childList: true, subtree: true });
    return registerOwnedCleanup(() => {
        active = false;
        observer.disconnect();
    }, owner);
}

export function getDeviceCpuCores() {
    return typeof navigator !== "undefined" && navigator.hardwareConcurrency ? Number(navigator.hardwareConcurrency) : 0;
}

export function createWorkerTaskQueue(workerUrl, concurrency) {
    const owner = currentOwner;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    const limit = Math.max(1, Number(concurrency) || 2);
    const queue = [];
    const activeTasks = new Set();
    let active = 0;
    let disposed = false;
    const processQueue = () => {
        if (disposed || (owner && owner.disposed) || active >= limit || queue.length === 0) return;
        const item = queue.shift();
        active++;
        activeTasks.add(item);
        const task = runWithOwner(owner, boundary, suspense, () => runWorkerTask(workerUrl, item.payload));
        task.then((result) => runWithOwner(owner, boundary, suspense, () => {
            if (disposed) return;
            activeTasks.delete(item);
            active--;
            item.resolve(result);
            processQueue();
        })).catch((error) => runWithOwner(owner, boundary, suspense, () => {
            if (disposed) return;
            activeTasks.delete(item);
            active--;
            item.resolve(__tyrusWebErr({ code: "ERR_WEB_WORKER_TASK_FAILED", message: __tyrusWebErrorMessage(error) }));
            processQueue();
        }));
    };
    registerOwnedCleanup(() => {
        disposed = true;
        const error = __tyrusWebErr({ code: "ERR_WEB_WORKER_DISPOSED", message: "The worker queue owner has been disposed." });
        for (const item of activeTasks) item.resolve(error);
        for (const item of queue) item.resolve(error);
        activeTasks.clear();
        queue.length = 0;
    }, owner);
    return (taskPayload) => {
        if (disposed || (owner && owner.disposed)) return Promise.resolve(__tyrusWebErr({ code: "ERR_WEB_WORKER_DISPOSED", message: "The worker queue owner has been disposed." }));
        return new Promise((resolve) => {
            queue.push({ payload: String(taskPayload ?? ""), resolve });
            processQueue();
        });
    };
}

export function createPageVisibilityTracker(onVisible, onHidden) {
    if (typeof document === "undefined") return () => {};
    const owner = currentOwner;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    let active = true;
    const handler = () => {
        if (!active) return;
        runWithOwner(owner, boundary, suspense, () => {
            if (document.hidden) {
                if (typeof onHidden === "function") onHidden();
            } else if (typeof onVisible === "function") onVisible();
        });
    };
    document.addEventListener("visibilitychange", handler);
    return registerOwnedCleanup(() => {
        active = false;
        document.removeEventListener("visibilitychange", handler);
    }, owner);
}

export async function createScreenOrientationLock(orientation) {
    return lockScreenOrientationResult(String(orientation || "portrait"));
}

export function unlockScreenOrientationLock() {
    if (typeof screen !== "undefined" && screen.orientation && typeof screen.orientation.unlock === "function") {
        try { screen.orientation.unlock(); } catch {}
    }
}

export function createCssClassToggle(selector, className, when) {
    if (typeof document === "undefined" || !selector || !className) return;
    const el = document.querySelector(selector);
    if (el) {
        if (Boolean(when)) {
            el.classList.add(String(className));
        } else {
            el.classList.remove(String(className));
        }
    }
}

export function createHoverCard(targetSelector, cardSelector, delayMs) {
    if (typeof document === "undefined" || !targetSelector || !cardSelector) return () => {};
    const target = document.querySelector(targetSelector);
    const card = document.querySelector(cardSelector);
    if (!target || !card) return () => {};
    const delay = Math.max(0, Number(delayMs) || 150);
    let timer = 0;
    const show = () => {
        clearTimeout(timer);
        timer = setTimeout(() => { card.style.display = "block"; }, delay);
    };
    const hide = () => {
        clearTimeout(timer);
        timer = setTimeout(() => { card.style.display = "none"; }, delay);
    };
    target.addEventListener("mouseenter", show);
    target.addEventListener("mouseleave", hide);
    card.addEventListener("mouseenter", show);
    card.addEventListener("mouseleave", hide);
    const teardown = () => {
        clearTimeout(timer);
        target.removeEventListener("mouseenter", show);
        target.removeEventListener("mouseleave", hide);
        card.removeEventListener("mouseenter", show);
        card.removeEventListener("mouseleave", hide);
    };
    onCleanup(teardown);
    return teardown;
}

export function createLongPressListener(selector, delayMs, onLongPress) {
    if (typeof document === "undefined" || !selector || typeof onLongPress !== "function") return () => {};
    const el = document.querySelector(selector);
    if (!el) return () => {};
    const requestedDelay = Number(delayMs);
    const ms = Number.isFinite(requestedDelay) ? Math.max(0, requestedDelay) : 500;
    let timer = 0;
    const start = () => {
        clearTimeout(timer);
        timer = setTimeout(() => {
            timer = 0;
            onLongPress();
        }, ms);
    };
    const cancel = () => {
        clearTimeout(timer);
        timer = 0;
    };
    el.addEventListener("mousedown", start);
    el.addEventListener("mouseup", cancel);
    el.addEventListener("mouseleave", cancel);
    el.addEventListener("touchstart", start, { passive: true });
    el.addEventListener("touchmove", cancel, { passive: true });
    el.addEventListener("touchend", cancel);
    el.addEventListener("touchcancel", cancel);
    el.addEventListener("pointercancel", cancel);
    const teardown = () => {
        clearTimeout(timer);
        el.removeEventListener("mousedown", start);
        el.removeEventListener("mouseup", cancel);
        el.removeEventListener("mouseleave", cancel);
        el.removeEventListener("touchstart", start);
        el.removeEventListener("touchmove", cancel);
        el.removeEventListener("touchend", cancel);
        el.removeEventListener("touchcancel", cancel);
        el.removeEventListener("pointercancel", cancel);
    };
    onCleanup(teardown);
    return teardown;
}

export function createClickAwayListener(targetSelector, onClickAway) {
    if (typeof document === "undefined" || !targetSelector || typeof onClickAway !== "function") return () => {};
    const el = document.querySelector(targetSelector);
    if (!el) return () => {};
    const handler = (e) => {
        const path = typeof e.composedPath === "function" ? e.composedPath() : [];
        const isInside = path.length > 0 ? path.includes(el) : el.contains(e.target);
        if (!isInside) {
            onClickAway();
        }
    };
    document.addEventListener("click", handler);
    const teardown = () => document.removeEventListener("click", handler);
    onCleanup(teardown);
    return teardown;
}

export function createSessionStorageStore(key, initialValue) {
    const k = String(key || "");
    return (action, val) => {
        if (typeof sessionStorage === "undefined") return String(initialValue ?? "");
        try {
            if (action === "get") {
                const v = sessionStorage.getItem(k);
                return v != null ? String(v) : String(initialValue ?? "");
            }
            if (action === "set") {
                sessionStorage.setItem(k, String(val ?? ""));
                return String(val ?? "");
            }
            if (action === "remove") {
                sessionStorage.removeItem(k);
                return "";
            }
        } catch (_) {
            return String(initialValue ?? "");
        }
        return "";
    };
}

export function createLocalStorageStore(key, initialValue) {
    const k = String(key || "");
    return (action, val) => {
        if (typeof localStorage === "undefined") return String(initialValue ?? "");
        try {
            if (action === "get") {
                const v = localStorage.getItem(k);
                return v != null ? String(v) : String(initialValue ?? "");
            }
            if (action === "set") {
                localStorage.setItem(k, String(val ?? ""));
                return String(val ?? "");
            }
            if (action === "remove") {
                localStorage.removeItem(k);
                return "";
            }
        } catch (_) {
            return String(initialValue ?? "");
        }
        return "";
    };
}

export function createFpsMeter(onFpsUpdate) {
    if (typeof window === "undefined" || typeof onFpsUpdate !== "function") return () => {};
    let frames = 0;
    let lastTime = performance.now();
    let animId = 0;
    const loop = (now) => {
        frames++;
        if (now - lastTime >= 1000) {
            onFpsUpdate(Math.round((frames * 1000) / (now - lastTime)));
            frames = 0;
            lastTime = now;
        }
        animId = requestAnimationFrame(loop);
    };
    animId = requestAnimationFrame(loop);
    const teardown = () => cancelAnimationFrame(animId);
    onCleanup(teardown);
    return teardown;
}

export function createFocusTrapContainer(containerSelector) {
    if (typeof document === "undefined" || !containerSelector) return () => {};
    const container = document.querySelector(containerSelector);
    if (!container) return () => {};
    const focusableSelectors = 'a[href], button:not([disabled]), textarea:not([disabled]), input:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])';
    const previousFocus = document.activeElement;
    const hadTabIndex = container.hasAttribute("tabindex");
    let addedTabIndex = false;
    const focusables = () => Array.from(container.querySelectorAll(focusableSelectors));
    const handler = (e) => {
        if (e.key !== "Tab") return;
        const items = focusables();
        if (items.length === 0) {
            e.preventDefault();
            container.focus();
            return;
        }
        const first = items[0];
        const last = items[items.length - 1];
        if (!items.includes(document.activeElement)) {
            e.preventDefault();
            (e.shiftKey ? last : first).focus();
        } else if (e.shiftKey && document.activeElement === first) {
            e.preventDefault();
            last.focus();
        } else if (!e.shiftKey && document.activeElement === last) {
            e.preventDefault();
            first.focus();
        }
    };
    container.addEventListener("keydown", handler);
    const items = focusables();
    if (items.length > 0) {
        if (!items.includes(document.activeElement)) items[0].focus();
    } else {
        if (!hadTabIndex) {
            container.setAttribute("tabindex", "-1");
            addedTabIndex = true;
        }
        container.focus();
    }
    let active = true;
    const teardown = () => {
        if (!active) return;
        active = false;
        container.removeEventListener("keydown", handler);
        if (addedTabIndex) container.removeAttribute("tabindex");
        if (previousFocus && previousFocus.isConnected !== false && typeof previousFocus.focus === "function") {
            previousFocus.focus();
        }
    };
    onCleanup(teardown);
    return teardown;
}

export function createSmoothScrollTop(smooth) {
    if (typeof window !== "undefined") {
        window.scrollTo({ top: 0, behavior: smooth ? "smooth" : "auto" });
    }
}

export function createSmoothScrollBottom(smooth) {
    if (typeof window !== "undefined" && typeof document !== "undefined") {
        window.scrollTo({
            top: Math.max(document.body.scrollHeight, document.documentElement.scrollHeight),
            behavior: smooth ? "smooth" : "auto"
        });
    }
}

export function createDynamicFavicon(emojiOrUrl) {
    if (typeof document === "undefined" || !emojiOrUrl) return;
    let link = document.querySelector("link[rel*='icon']");
    if (!link) {
        link = document.createElement("link");
        link.rel = "shortcut icon";
        document.head.appendChild(link);
    }
    const val = String(emojiOrUrl);
    if (val.startsWith("http") || val.startsWith("data:") || val.startsWith("/")) {
        link.href = val;
    } else {
        const canvas = document.createElement("canvas");
        canvas.width = 32;
        canvas.height = 32;
        const ctx = canvas.getContext("2d");
        if (ctx) {
            ctx.font = "28px sans-serif";
            ctx.textAlign = "center";
            ctx.textBaseline = "middle";
            ctx.fillText(val, 16, 18);
            link.href = canvas.toDataURL("image/png");
        }
    }
}

export function For(props, children) {
    return {
        tag: For,
        props: props || {},
        children: children || [],
        __isVNode: true,
        __isFor: true,
    };
}

export function VirtualFor(props, children) {
    return {
        tag: VirtualFor,
        props: props || {},
        children: children || [],
        __isVNode: true,
        __isVirtualFor: true,
    };
}

export function Switch(props, children) {
    return {
        tag: Switch,
        props: props || {},
        children: children || [],
        __isVNode: true,
        __isSwitch: true,
    };
}

export function Match(props, children) {
    return {
        tag: Match,
        props: props || {},
        children: children || [],
        __isVNode: true,
        __isMatch: true,
    };
}

export function ErrorBoundary(props, children) {
    return {
        tag: ErrorBoundary,
        props: props || {},
        children: children || [],
        __isVNode: true,
        __isErrorBoundary: true,
    };
}

export function Suspense(props, children) {
    return {
        tag: Suspense,
        props: props || {},
        children: children || [],
        __isVNode: true,
        __isSuspense: true,
    };
}

export function Task(props, children) {
    const task = props && props.task;
    if (!task || typeof task.run !== "function") {
        throw new TypeError("Task expects a task handle in its `task` prop");
    }
    onCleanup(() => task.cancel());
    if ((!props || props.autoRun !== false) && task.status === "idle") task.run();
    return children || [];
}

export function resource(fetcher, initial) {
    const [data, setData] = signal(initial !== undefined ? initial : null);
    const [loading, setLoading] = signal(true);
    const [error, setError] = signal(null);
    const [status, setStatus] = signal("pending");
    const owner = currentOwner;
    const suspense = currentSuspense;
    const errorBoundary = currentErrorBoundary;
    let generation = 0;
    let active = true;
    let requestPending = true;
    let activeController = null;

    if (owner && !owner.disposed) {
        owner.cleanups.push(() => {
            active = false;
            generation += 1;
            if (activeController) {
                activeController.abort();
                activeController = null;
            }
        });
    }

    const startRequest = () => {
        if (!active) return Promise.resolve(data());
        const requestGeneration = ++generation;
        if (activeController) activeController.abort();
        const controller = typeof AbortController === "function" ? new AbortController() : null;
        activeController = controller;
        requestPending = true;
        setLoading(true);
        setError(null);
        setStatus("pending");

        let result;
        try {
            result = typeof fetcher === "function" ? fetcher(controller ? controller.signal : undefined) : fetcher;
        } catch (err) {
            if (active && requestGeneration === generation) {
                activeController = null;
                requestPending = false;
                setError(err);
                setLoading(false);
                setStatus("error");
                if (errorBoundary) errorBoundary(err);
            }
            return Promise.reject(err);
        }

        if (!result || typeof result.then !== "function") {
            if (active && requestGeneration === generation) {
                activeController = null;
                requestPending = false;
                setData(result);
                setLoading(false);
                setStatus("success");
            }
            return Promise.resolve(result);
        }

        const request = Promise.resolve(result).then((value) => {
            if (active && requestGeneration === generation) {
                activeController = null;
                requestPending = false;
                setData(value);
                setLoading(false);
                setStatus("success");
            }
            return value;
        }, (err) => {
            if (active && requestGeneration === generation) {
                activeController = null;
                requestPending = false;
                setError(err);
                setLoading(false);
                setStatus("error");
                if (errorBoundary) errorBoundary(err);
            }
            throw err;
        });
        if (suspense) suspense.add(request);
        return request;
    };

    const refetch = () => {
        startRequest().catch(() => {});
    };

    const cancel = () => {
        if (!active || !requestPending) return;
        generation += 1;
        requestPending = false;
        if (activeController) {
            activeController.abort();
            activeController = null;
        }
        setError(null);
        setLoading(false);
        setStatus("cancelled");
    };

    startRequest().catch(() => {});

    const reader = () => data();
    Object.defineProperty(reader, "loading", {
        get() {
            return loading();
        },
        configurable: true,
    });
    Object.defineProperty(reader, "error", {
        get() {
            return error();
        },
        configurable: true,
    });
    Object.defineProperty(reader, "status", {
        get() {
            return status();
        },
        configurable: true,
    });
    reader.mutate = (val) => {
        if (!active) return;
        generation += 1;
        if (activeController) {
            activeController.abort();
            activeController = null;
        }
        setData(val);
        setError(null);
        setLoading(false);
        setStatus("success");
    };
    reader.refetch = refetch;
    reader.cancel = cancel;

    return [reader, refetch];
}

export function createTask(work, concurrency = "latest") {
    if (typeof work !== "function") throw new TypeError("createTask expects a work function");
    if (!["latest", "parallel", "queue"].includes(concurrency)) {
        throw new TypeError("createTask concurrency must be `latest`, `parallel`, or `queue`");
    }

    const [status, setStatus] = signal("idle");
    const [pending, setPending] = signal(false);
    const [value, setValue] = signal(undefined);
    const [error, setError] = signal(undefined);
    const [exception, setException] = signal(undefined);
    const owner = currentOwner;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    const active = new Map();
    const queue = [];
    let generation = 0;
    let disposed = false;

    const refreshPending = () => setPending(active.size > 0 || queue.length > 0);
    const abortActive = () => {
        for (const controller of active.values()) controller?.abort();
        active.clear();
    };
    const reportException = (job, caught) => {
        if (disposed || job.id !== generation) return;
        setError(undefined);
        setException(caught);
        setStatus("failure");
        if (boundary) boundary(caught);
        else console.error("Task error:", caught);
    };
    const finishJob = (job, controller, result, caught, failed = false) => {
        active.delete(job.id);
        if (!disposed && job.id === generation) {
            if (failed) {
                reportException(job, caught);
            } else if (result && result.tag === 0) {
                setValue(result.value);
                setError(undefined);
                setException(undefined);
                setStatus("success");
            } else if (result && result.tag === 1) {
                setError(result.error);
                setException(undefined);
                setStatus("failure");
            } else {
                reportException(job, new TypeError("Task work must fulfill with a Result value"));
            }
        }
        if (concurrency === "queue" && !disposed && queue.length > 0) {
            launch(queue.shift());
        } else {
            refreshPending();
        }
        return controller;
    };
    const launch = (job) => {
        const controller = typeof AbortController === "function" ? new AbortController() : null;
        active.set(job.id, controller);
        refreshPending();
        const request = Promise.resolve().then(() => {
            if (disposed || (concurrency === "latest" && job.id !== generation)) return undefined;
            return runWithOwner(owner, boundary, suspense, () => work(controller ? controller.signal : undefined));
        }).then(
            (result) => finishJob(job, controller, result, undefined),
            (caught) => finishJob(job, controller, undefined, caught, true)
        );
        if (suspense) suspense.add(request);
    };
    const run = () => {
        if (disposed) return;
        const job = { id: ++generation };
        setStatus("pending");
        setError(undefined);
        setException(undefined);
        if (concurrency === "latest") abortActive();
        if (concurrency === "queue" && active.size > 0) queue.push(job);
        else launch(job);
    };
    const cancel = () => {
        if (disposed || (!active.size && queue.length === 0)) return;
        generation += 1;
        queue.length = 0;
        abortActive();
        setError(undefined);
        setException(undefined);
        setPending(false);
        setStatus("cancelled");
    };

    if (owner && !owner.disposed) {
        owner.cleanups.push(() => {
            disposed = true;
            generation += 1;
            queue.length = 0;
            abortActive();
            setPending(false);
        });
    }

    const handle = { run, cancel };
    Object.defineProperties(handle, {
        status: { get: status, enumerable: true },
        pending: { get: pending, enumerable: true },
        value: { get: value, enumerable: true },
        error: { get: error, enumerable: true },
        exception: { get: exception, enumerable: true },
    });
    return handle;
}

const __tyrusWebOk = (value) => ({ tag: 0, value });
const __tyrusWebErr = (error) => ({ tag: 1, error });
const __tyrusWebErrorMessage = (error) => {
    try {
        const message = error instanceof Error ? String(error.message) : String(error);
        return message.length > 512 ? message.slice(0, 512) : message;
    } catch (_) {
        return "The browser request failed.";
    }
};
const __tyrusWebErrorName = (error) => {
    try {
        return error && typeof error.name === "string" ? error.name : "";
    } catch (_) {
        return "";
    }
};
const __tyrusWebErrorCode = (error, fallback, aborted) => {
    try {
        return error && error.name === "AbortError" ? aborted : fallback;
    } catch (_) {
        return fallback;
    }
};

export async function fetchJson(url, signal) {
    return __tyrusWebRequestJson("GET", url, undefined, signal, "FETCH");
}

let currentTransitionCount = 0;
const [isGlobalPending, setIsGlobalPending] = signal(false);

function scheduleTransitionCallback(fn) {
    if (typeof window === "undefined" || typeof window.setTimeout !== "function") {
        try {
            return Promise.resolve(fn());
        } catch (error) {
            return Promise.reject(error);
        }
    }
    const owner = currentOwner && !currentOwner.disposed ? currentOwner : null;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    return new Promise((resolve, reject) => {
        let settled = false;
        let timer = 0;
        const removeOwnerCleanup = () => {
            if (!owner) return;
            const index = owner.cleanups.indexOf(cancel);
            if (index !== -1) owner.cleanups.splice(index, 1);
        };
        const cancel = () => {
            if (settled) return;
            settled = true;
            window.clearTimeout(timer);
            removeOwnerCleanup();
            resolve();
        };
        timer = window.setTimeout(() => {
            if (settled) return;
            settled = true;
            removeOwnerCleanup();
            if (owner && owner.disposed) {
                resolve();
                return;
            }
            let result;
            try {
                result = runWithOwner(owner, boundary, suspense, fn);
            } catch (error) {
                reject(error);
                return;
            }
            Promise.resolve(result).then(resolve, reject);
        }, 0);
        if (owner) owner.cleanups.push(cancel);
    });
}

export function startTransition(fn) {
    setIsGlobalPending(true);
    currentTransitionCount++;
    const finish = () => {
        currentTransitionCount = Math.max(0, currentTransitionCount - 1);
        if (currentTransitionCount === 0) {
            setIsGlobalPending(false);
        }
    };
    return scheduleTransitionCallback(fn).then(
        () => finish(),
        (error) => {
            finish();
            throw error;
        }
    );
}

export function transition(fn) {
    if (typeof fn === "function") {
        return startTransition(fn);
    }
    const [pending, setPending] = signal(false);
    let pendingCount = 0;
    const run = (task) => {
        pendingCount++;
        setPending(true);
        const finish = () => {
            pendingCount = Math.max(0, pendingCount - 1);
            setPending(pendingCount > 0);
        };
        return scheduleTransitionCallback(task).then(
            () => finish(),
            (error) => {
                finish();
                throw error;
            }
        );
    };
    return [pending, run];
}

function escapeAttr(str) {
    return String(str)
        .replace(/&/g, "&amp;")
        .replace(/"/g, "&quot;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;");
}

export function renderToString(vnode) {
    if (vnode === null || vnode === undefined || vnode === false) {
        return "";
    }
    if (typeof vnode === "number" || typeof vnode === "bigint") {
        return String(vnode);
    }
    if (typeof vnode === "string") {
        return escapeHtml(vnode);
    }
    if (Array.isArray(vnode)) {
        return vnode.map(renderToString).join("");
    }
    if (typeof vnode === "function") {
        return renderToString(vnode());
    }
    if (typeof vnode !== "object") {
        return escapeHtml(String(vnode));
    }
    if (vnode.__rawHtml !== undefined) {
        return String(vnode.__rawHtml);
    }
    if (vnode.tag === Show || vnode.__isShow) {
        const whenProp = vnode.props ? vnode.props.when : null;
        const fallbackProp = vnode.props ? vnode.props.fallback : null;
        const childrenList = vnode.children || [];
        const cond = typeof whenProp === "function" ? whenProp() : Boolean(whenProp);
        if (cond) {
            return childrenList.length === 1 ? renderToString(childrenList[0]) : childrenList.map(renderToString).join("");
        }
        return fallbackProp !== undefined && fallbackProp !== null ? renderToString(fallbackProp) : "";
    }
    if (vnode.tag === For || vnode.__isFor) {
        const eachProp = vnode.props ? vnode.props.each : [];
        const fallbackProp = vnode.props ? vnode.props.fallback : null;
        const renderItem = rowRenderer(vnode);
        const raw = typeof eachProp === "function" ? eachProp() : eachProp;
        const items = Array.isArray(raw) ? raw : [];
        if (items.length === 0) {
            return fallbackProp !== undefined && fallbackProp !== null ? renderToString(fallbackProp) : "";
        }
        if (!renderItem) {
            return items.map(renderToString).join("");
        }
        return items.map((item, index) => renderToString(renderItem(item, index))).join("");
    }
    if (vnode.tag === VirtualFor || vnode.__isVirtualFor) {
        const props = vnode.props || {};
        const raw = typeof props.each === "function" ? props.each() : props.each;
        const items = Array.isArray(raw) ? raw : [];
        const itemHeight = Number(props.itemHeight);
        const height = Number(props.height);
        const overscan = props.overscan === undefined ? 3 : Number(props.overscan);
        if (!Number.isSafeInteger(itemHeight) || itemHeight <= 0 || itemHeight > 2147483647 || !Number.isSafeInteger(height) || height <= 0 || height > 2147483647 || !Number.isSafeInteger(overscan) || overscan < 0 || overscan > 1000) {
            throw new Error("VirtualFor requires positive integer itemHeight and height, and an integer overscan from 0 to 1000");
        }
        const window = calculateVirtualWindow(items.length, itemHeight, height, 0, overscan);
        if (items.length * itemHeight > 2147483647) throw new Error("VirtualFor total content height exceeds the supported pixel range");
        const renderItem = rowRenderer(vnode);
        if (!renderItem) throw new Error("VirtualFor requires a render function child");
        if (items.length === 0) return props.fallback === undefined ? "" : renderToString(props.fallback);
        const visible = items.slice(window.startIndex, window.endIndex);
        const rows = visible.map((item, index) => renderToString(renderItem(item, window.startIndex + index))).join("");
        const label = props["aria-label"] === undefined ? "" : ` aria-label="${escapeAttr(String(props["aria-label"]))}"`;
        const className = props.className === undefined ? "" : ` class="${escapeAttr(String(props.className))}"`;
        const bottom = Math.max(0, window.totalHeight - window.offsetY - visible.length * itemHeight);
        return `<div${className}${label} role="region" tabindex="0" style="height:${height}px;overflow-y:auto"><div aria-hidden="true" style="height:${window.offsetY}px"></div>${rows}<div aria-hidden="true" style="height:${bottom}px"></div></div>`;
    }
    if (vnode.tag === Switch || vnode.__isSwitch) {
        const fallbackProp = vnode.props ? vnode.props.fallback : null;
        const childrenList = vnode.children || [];
        for (const child of childrenList) {
            if (!child || (child.tag !== Match && !child.__isMatch)) continue;
            const whenProp = child.props ? child.props.when : null;
            const cond = typeof whenProp === "function" ? whenProp() : Boolean(whenProp);
            if (cond) {
                const matchChildren = child.children || [];
                return matchChildren.length === 1 ? renderToString(matchChildren[0]) : matchChildren.map(renderToString).join("");
            }
        }
        return fallbackProp !== undefined && fallbackProp !== null ? renderToString(fallbackProp) : "";
    }
    if (vnode.tag === Match || vnode.__isMatch) {
        // A Match only means something to the Switch that reads it.
        return "";
    }
    if (vnode.tag === ErrorBoundary || vnode.__isErrorBoundary) {
        const fallbackProp = vnode.props ? vnode.props.fallback : null;
        const childrenList = vnode.children || [];
        try {
            return childrenList.length === 1 ? renderToString(childrenList[0]) : childrenList.map(renderToString).join("");
        } catch (err) {
            if (typeof fallbackProp === "function") {
                return renderToString(fallbackProp(err, () => {}));
            }
            return fallbackProp !== undefined && fallbackProp !== null ? renderToString(fallbackProp) : escapeHtml(String(err));
        }
    }
    if (vnode.tag === Suspense || vnode.__isSuspense) {
        const childrenList = vnode.children || [];
        return childrenList.length === 1 ? renderToString(childrenList[0]) : childrenList.map(renderToString).join("");
    }
    if (vnode.tag === Portal || vnode.__isPortal) {
        const childrenList = vnode.children || [];
        return childrenList.length === 1 ? renderToString(childrenList[0]) : childrenList.map(renderToString).join("");
    }
    if (vnode.tag === Dynamic || vnode.__isDynamic) {
        const comp = __tyrus_resolve_dynamic_component(vnode.props);
        const restProps = Object.assign({}, vnode.props);
        delete restProps.component;
        const childrenList = vnode.children || [];
        if (typeof comp === "function") {
            return renderToString(comp(restProps, childrenList));
        }
        if (typeof comp === "string") {
            return renderToString({
                tag: comp,
                props: restProps,
                children: childrenList,
                __isVNode: true,
            });
        }
        return "";
    }
    if (typeof vnode.tag === "function") {
        const previousOutlet = __tyrus_current_route_outlet;
        if (Object.prototype.hasOwnProperty.call(vnode, "__tyrusRouteOutlet")) {
            __tyrus_current_route_outlet = vnode.__tyrusRouteOutlet;
        }
        try {
            const nextVNode = vnode.tag(vnode.props, vnode.children);
            return renderToString(nextVNode);
        } finally {
            __tyrus_current_route_outlet = previousOutlet;
        }
    }

    const tag = vnode.tag || "div";
    const attrs = [];
    if (vnode.props) {
        for (const [key, val] of Object.entries(vnode.props)) {
            if (key === "ref" || key.startsWith("on")) continue;
            const evaluated = typeof val === "function" ? val() : val;
            if (evaluated === null || evaluated === undefined || evaluated === false) continue;
            if (key === "className" || key === "class") {
                attrs.push(`class="${escapeAttr(String(evaluated))}"`);
            } else if (key === "classList" && typeof evaluated === "object") {
                const classes = Object.entries(evaluated)
                    .filter(([, active]) => Boolean(active))
                    .map(([cls]) => cls);
                if (classes.length > 0) {
                    attrs.push(`class="${escapeAttr(classes.join(" "))}"`);
                }
            } else if (key === "style" && typeof evaluated === "object") {
                const styleStr = Object.entries(evaluated)
                    .map(([k, v]) => `${k.replace(/[A-Z]/g, m => '-' + m.toLowerCase())}:${v}`)
                    .join(";");
                attrs.push(`style="${escapeAttr(styleStr)}"`);
            } else if (typeof evaluated === "boolean") {
                if (evaluated) attrs.push(key);
            } else {
                attrs.push(`${key}="${escapeAttr(String(evaluated))}"`);
            }
        }
    }

    const attrStr = attrs.length > 0 ? " " + attrs.join(" ") : "";
    const voidTags = new Set(["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"]);
    if (voidTags.has(tag.toLowerCase())) {
        return `<${tag}${attrStr} />`;
    }

    const childrenStr = (vnode.children || []).map(renderToString).join("");
    return `<${tag}${attrStr}>${childrenStr}</${tag}>`;
}

export async function postJson(url, body, signal) {
    return __tyrusWebRequestJson("POST", url, body, signal, "POST");
}

async function __tyrusWebRequestJson(method, url, body, signal, codePrefix) {
    let serialized;
    if (method !== "GET" && method !== "DELETE") {
        try {
            serialized = JSON.stringify(body, __tyrus_js_json_value);
            if (typeof serialized !== "string") {
                return __tyrusWebErr({ code: `ERR_WEB_${codePrefix}_SERIALIZE`, message: "The request body is not JSON-serializable." });
            }
        } catch (error) {
            return __tyrusWebErr({ code: `ERR_WEB_${codePrefix}_SERIALIZE`, message: __tyrusWebErrorMessage(error) });
        }
    }
    let res;
    try {
        res = await window.fetch(url, {
            method,
            ...(serialized === undefined ? {} : { headers: { "Content-Type": "application/json" }, body: serialized }),
            ...(signal === undefined ? {} : { signal }),
        });
    } catch (error) {
        return __tyrusWebErr({ code: __tyrusWebErrorCode(error, `ERR_WEB_${codePrefix}_REQUEST`, `ERR_WEB_${codePrefix}_ABORTED`), message: __tyrusWebErrorMessage(error) });
    }
    if (!res.ok) {
        return __tyrusWebErr({ code: `ERR_WEB_${codePrefix}_HTTP`, message: __tyrusWebErrorMessage(`HTTP ${res.status}: ${res.statusText}`) });
    }
    try {
        return __tyrusWebOk(await res.json());
    } catch (error) {
        return __tyrusWebErr({ code: `ERR_WEB_${codePrefix}_JSON`, message: __tyrusWebErrorMessage(error) });
    }
}

async function __tyrusWebRequestText(url, signal) {
    let response;
    try {
        response = await window.fetch(url, signal === undefined ? undefined : { signal });
    } catch (error) {
        return __tyrusWebErr({ code: __tyrusWebErrorCode(error, "ERR_WEB_TEXT_REQUEST", "ERR_WEB_TEXT_ABORTED"), message: __tyrusWebErrorMessage(error) });
    }
    if (!response.ok) {
        return __tyrusWebErr({ code: "ERR_WEB_TEXT_HTTP", message: __tyrusWebErrorMessage(`HTTP ${response.status}: ${response.statusText}`) });
    }
    try {
        return __tyrusWebOk(await response.text());
    } catch (error) {
        return __tyrusWebErr({ code: "ERR_WEB_TEXT_READ", message: __tyrusWebErrorMessage(error) });
    }
}

export function h(tag, props, ...children) {
    const flatChildren = children.flat(Infinity).filter(c => c !== null && c !== undefined && c !== false);
    return {
        tag,
        props: props || {},
        children: flatChildren,
        __isVNode: true,
    };
}

export function rawHtml(html) {
    return {
        __rawHtml: html,
        __isVNode: true,
    };
}

const SVG_NAMESPACE = "http://www.w3.org/2000/svg";
const SVG_TEXT_TAGS = new Set(["text", "tspan", "textPath"]);

/** An element that takes no part in the layout and holds what can change. A
 * browser draws nothing of an HTML element inside a drawing, so there it is one
 * of the drawing. */
function slotElement(className, namespace) {
    let slot;
    if (namespace === null) {
        slot = document.createElement("span");
        slot.style.display = "contents";
    } else {
        slot = document.createElementNS(SVG_NAMESPACE, namespace === "svg-text" ? "tspan" : "g");
    }
    if (className) setDomClass(slot, className, namespace !== null);
    return slot;
}

/** The function a list calls for each of its rows. */
function rowRenderer(vnode) {
    const child = vnode.children?.[0];
    if (typeof child !== "function") return null;
    return child.__tyrusLive ? child() : child;
}

/** A value written between tags. Where a component runs once, it is read again
 * whenever a signal it depends on changes; a component that runs again on every
 * change reads it on the spot. */
export function __tyrus_live(read) {
    if (currentComponentState) return read();
    read.__tyrusLive = true;
    return read;
}

export function render(vnode, namespace = null) {
    if (vnode === null || vnode === undefined || vnode === false) {
        return document.createTextNode("");
    }
    if (Array.isArray(vnode)) {
        const frag = document.createDocumentFragment();
        for (const item of vnode) {
            frag.appendChild(render(item, namespace));
        }
        return frag;
    }
    if (typeof vnode === "function") {
        const container = slotElement("tyrus-reactive-slot", namespace);
        __tyrus_dom_unpatchable.add(container);
        let reads = 0;
        let renderGeneration = 0;
        const dispose = effect(() => {
            const generation = ++renderGeneration;
            const previousBoundary = currentErrorBoundary;
            if (typeof vnode.__tyrusErrorBoundary === "function") {
                currentErrorBoundary = vnode.__tyrusErrorBoundary;
            }
            try {
                const next = vnode();
                reads = currentEffect.dependencies.size;
                if (typeof next === "function" || (next && next.__isVNode)) {
                    const nextDom = render(next, namespace);
                    if (generation === renderGeneration) container.replaceChildren(nextDom);
                } else if (Array.isArray(next)) {
                    const listContainer = slotElement("tyrus-list-slot", namespace);
                    for (const item of next) {
                        listContainer.appendChild(render(item, namespace));
                    }
                    if (generation === renderGeneration) container.replaceChildren(listContainer);
                } else {
                    const textVal = String(next ?? "");
                    const textNode = document.createTextNode(textVal);
                    if (generation === renderGeneration) container.replaceChildren(textNode);
                }
            } finally {
                currentErrorBoundary = previousBoundary;
            }
        });
        if (vnode.__tyrusLive && reads === 0) {
            // Nothing it read can change, so its content needs no slot.
            const content = document.createDocumentFragment();
            content.append(...container.childNodes);
            return content;
        }
        return container;
    }
    if (typeof vnode !== "object" || !vnode.__isVNode) {
        return document.createTextNode(String(vnode));
    }
    if (vnode.__rawHtml !== undefined) {
        const span = document.createElement("span");
        span.innerHTML = vnode.__rawHtml;
        return span;
    }
    if (vnode.tag === Show || vnode.__isShow) {
        const fallbackProp = vnode.props ? vnode.props.fallback : null;
        const childrenList = vnode.children || [];
        return render(() => {
            const whenProp = vnode.props ? vnode.props.when : null;
            const cond = typeof whenProp === "function" ? whenProp() : Boolean(whenProp);
            if (cond) {
                return childrenList.length === 1 ? childrenList[0] : childrenList;
            }
            return fallbackProp !== undefined ? fallbackProp : null;
        }, namespace);
    }
    if (vnode.tag === For || vnode.__isFor) {
        const listProps = vnode.props || {};
        const fallbackProp = listProps.fallback;
        const keyBy = listProps.keyBy;
        const renderItem = rowRenderer(vnode);
        const listOwner = createOwner(currentOwner);
        const wrapper = slotElement("tyrus-list-slot", namespace);
        let records = new Map();
        let fallbackOwner = null;
        let isEmpty = null;

        const renderRecord = (record, item, index) => {
            const prevOwner = currentOwner;
            const prevEffect = currentEffect;
            let renderOwner = record.renderOwner;
            if (!renderOwner) renderOwner = createOwner(record.owner);
            currentOwner = renderOwner;
            currentEffect = null;
            try {
                const itemVNode = renderItem ? renderItem(item, index) : item;

                if (record.component && typeof itemVNode?.tag === "function"
                    && itemVNode.tag === record.component.tag) {
                    record.component.updateProps(itemVNode.props || {}, itemVNode.children || []);
                    record.item = item;
                    record.index = index;
                    record.component.bump(version => version + 1);
                    return;
                }

                if (record.renderOwner) {
                    disposeOwner(record.renderOwner);
                    renderOwner = createOwner(record.owner);
                    currentOwner = renderOwner;
                }

                let renderedItem;
                let component = null;
                if (typeof itemVNode?.tag === "function") {
                    const instance = {
                        props: itemVNode.props || {},
                        children: itemVNode.children || [],
                    };
                    const [version, bump] = signal(0);
                    const componentOwner = createOwner(renderOwner);
                    const componentState = { signals: [], signalCursor: 0, signalCount: null, owner: componentOwner, hasRendered: false };
                    const props = new Proxy({}, {
                        get(_target, key) {
                            version();
                            return instance.props[key];
                        },
                        has(_target, key) {
                            version();
                            return key in instance.props;
                        },
                        ownKeys() {
                            version();
                            return Reflect.ownKeys(instance.props);
                        },
                        getOwnPropertyDescriptor(_target, key) {
                            version();
                            return Object.getOwnPropertyDescriptor(instance.props, key);
                        },
                    });
                    const children = new Proxy([], {
                        get(_target, key) {
                            version();
                            const value = instance.children[key];
                            return typeof value === "function" ? value.bind(instance.children) : value;
                        },
                        ownKeys() {
                            version();
                            return Reflect.ownKeys(instance.children);
                        },
                        getOwnPropertyDescriptor(_target, key) {
                            version();
                            return Object.getOwnPropertyDescriptor(instance.children, key);
                        },
                    });
                    component = {
                        tag: itemVNode.tag,
                        outputOwner: null,
                        nestedComponents: new Map(),
                        updateProps(nextProps, nextChildren) {
                            instance.props = nextProps;
                            instance.children = nextChildren;
                        },
                        bump,
                    };
                    const ownerBeforeComponent = currentOwner;
                    const effectBeforeComponent = currentEffect;
                    currentOwner = componentOwner;
                    currentEffect = null;
                    try {
                        effect(() => {
                            version();
                            if (component.outputOwner) disposeOwner(component.outputOwner);
                            const outputOwner = createOwner(componentOwner);
                            outputOwner.component = componentOwner;
                            component.outputOwner = outputOwner;
                            const previousOwner = currentOwner;
                            const previousEffect = currentEffect;
                            const previousComponentState = currentComponentState;
                            currentOwner = outputOwner;
                            componentState.signalCursor = 0;
                            componentState.renderComputation = currentEffect;
                            currentComponentState = componentState;
                            try {
                                const componentVNode = itemVNode.tag(props, children);
                                if (componentState.signalCount === null) {
                                    componentState.signalCount = componentState.signalCursor;
                                } else if (componentState.signalCursor !== componentState.signalCount) {
                                    throw new Error("A keyed component must call signal() in the same order on every render");
                                }
                                componentState.hasRendered = true;
                                currentEffect = null;
                                const previousNestedContext = currentNestedComponentContext;
                                const nextChildren = new Map();
                                const nestedContext = { previous: component.nestedComponents, next: nextChildren, cursor: 0 };
                                currentNestedComponentContext = nestedContext;
                                let renderedSuccessfully = false;
                                try {
                                    const nextDom = render(componentVNode, namespace);
                                    patchKeyedComponentDom(record.slot, nextDom, outputOwner);
                                    renderedItem = record.slot.firstChild;
                                    for (const [childIndex, child] of nestedContext.previous) {
                                        if (!nextChildren.has(childIndex)) disposeOwner(child.owner);
                                    }
                                    component.nestedComponents = nextChildren;
                                    renderedSuccessfully = true;
                                } finally {
                                    currentNestedComponentContext = previousNestedContext;
                                    if (!renderedSuccessfully) {
                                        for (const [childIndex, child] of nextChildren) {
                                            if (nestedContext.previous.get(childIndex) !== child) disposeOwner(child.owner);
                                        }
                                    }
                                }
                            } finally {
                                currentComponentState = previousComponentState;
                                currentEffect = previousEffect;
                                currentOwner = previousOwner;
                            }
                        });
                    } finally {
                        currentEffect = effectBeforeComponent;
                        currentOwner = ownerBeforeComponent;
                    }
                } else {
                    renderedItem = render(itemVNode, namespace);
                }
                if (!component) record.slot.replaceChildren(renderedItem);
                record.item = item;
                record.index = index;
                record.renderOwner = renderOwner;
                record.component = component;
            } catch (error) {
                if (!record.renderOwner || renderOwner !== record.renderOwner) disposeOwner(renderOwner);
                throw error;
            } finally {
                currentOwner = prevOwner;
                currentEffect = prevEffect;
            }
        };

        effect(() => {
            const eachValue = listProps.each;
            const raw = typeof eachValue === "function" ? eachValue() : eachValue;
            const items = Array.isArray(raw) ? raw : [];
            const keys = items.map((item, index) => {
                if (keyBy === undefined || keyBy === null || keyBy === "") return `index:${index}`;
                if (item === null || typeof item !== "object" || !Object.prototype.hasOwnProperty.call(item, keyBy)) {
                    throw new Error(`For keyBy '${String(keyBy)}' requires every item to have that own property`);
                }
                const value = item[keyBy];
                if (typeof value !== "string" && !(typeof value === "number" && Number.isFinite(value))) {
                    throw new Error(`For keyBy '${String(keyBy)}' values must be strings or finite numbers`);
                }
                return `${typeof value}:${String(value)}`;
            });
            if (new Set(keys).size !== keys.length) {
                throw new Error(`For keyBy '${String(keyBy)}' values must be unique`);
            }

            if (items.length === 0) {
                for (const record of records.values()) disposeOwner(record.owner);
                records.clear();
                if (isEmpty !== true) {
                    if (fallbackOwner) disposeOwner(fallbackOwner);
                    fallbackOwner = createOwner(listOwner);
                    const prevOwner = currentOwner;
                    const prevEffect = currentEffect;
                    currentOwner = fallbackOwner;
                    currentEffect = null;
                    try {
                        const fallback = fallbackProp !== undefined ? fallbackProp : null;
                        wrapper.replaceChildren(render(fallback, namespace));
                    } finally {
                        currentOwner = prevOwner;
                        currentEffect = prevEffect;
                    }
                }
                isEmpty = true;
                return;
            }

            if (isEmpty !== false && fallbackOwner) {
                disposeOwner(fallbackOwner);
                fallbackOwner = null;
            }
            const nextRecords = new Map();
            const orderedSlots = [];
            for (let index = 0; index < items.length; index++) {
                const key = keys[index];
                const item = items[index];
                let record = records.get(key);
                if (!record) {
                    const slot = slotElement("", namespace);
                    record = { key, item, index, slot, owner: createOwner(listOwner), renderOwner: null, component: null };
                    try {
                        renderRecord(record, item, index);
                    } catch (error) {
                        disposeOwner(record.owner);
                        throw error;
                    }
                } else if (!Object.is(record.item, item) || (record.index !== index && renderItem && renderItem.length > 1)) {
                    renderRecord(record, item, index);
                } else {
                    record.index = index;
                }
                nextRecords.set(key, record);
                orderedSlots.push(record.slot);
            }
            for (const [key, record] of records) {
                if (!nextRecords.has(key)) disposeOwner(record.owner);
            }
            records = nextRecords;
            for (let index = 0; index < orderedSlots.length; index++) {
                const current = wrapper.childNodes[index] || null;
                if (current !== orderedSlots[index]) wrapper.insertBefore(orderedSlots[index], current);
            }
            while (wrapper.childNodes.length > orderedSlots.length) {
                wrapper.removeChild(wrapper.lastChild);
            }
            isEmpty = false;
        });
        return wrapper;
    }
    if (vnode.tag === VirtualFor || vnode.__isVirtualFor) {
        const props = vnode.props || {};
        const eachProp = props.each;
        const itemHeight = Number(props.itemHeight);
        const height = Number(props.height);
        const overscan = props.overscan === undefined ? 3 : Number(props.overscan);
        const keyBy = props.keyBy;
        const fallback = props.fallback;
        const renderItem = rowRenderer(vnode);
        if (!Number.isSafeInteger(itemHeight) || itemHeight <= 0 || itemHeight > 2147483647 || !Number.isSafeInteger(height) || height <= 0 || height > 2147483647 || !Number.isSafeInteger(overscan) || overscan < 0 || overscan > 1000) {
            throw new Error("VirtualFor requires positive integer itemHeight and height, and an integer overscan from 0 to 1000");
        }
        if (typeof keyBy !== "string" || keyBy.length === 0) throw new Error("VirtualFor requires a non-empty keyBy property");
        if (!renderItem) throw new Error("VirtualFor requires a render function child");
        const container = document.createElement("div");
        container.style.height = `${height}px`;
        container.style.overflowY = "auto";
        container.style.overflowAnchor = "none";
        container.setAttribute("role", "region");
        container.tabIndex = 0;
        if (props.className !== undefined) container.className = String(props.className);
        if (props["aria-label"] !== undefined) container.setAttribute("aria-label", String(props["aria-label"]));
        const topSpacer = document.createElement("div");
        const bottomSpacer = document.createElement("div");
        topSpacer.setAttribute("aria-hidden", "true");
        bottomSpacer.setAttribute("aria-hidden", "true");
        topSpacer.style.height = "0px";
        bottomSpacer.style.height = "0px";
        const [visibleItems, setVisibleItems] = signal([]);
        let startIndex = 0;
        const list = render(For({ each: visibleItems, keyBy, fallback }, [
            (item, index) => renderItem(item, startIndex + index),
        ]));
        container.appendChild(topSpacer);
        container.appendChild(list);
        container.appendChild(bottomSpacer);
        const updateWindow = () => {
            const raw = typeof eachProp === "function" ? eachProp() : eachProp;
            const items = Array.isArray(raw) ? raw : [];
            const window = calculateVirtualWindow(items.length, itemHeight, height, container.scrollTop, overscan);
            if (items.length * itemHeight > 2147483647) throw new Error("VirtualFor total content height exceeds the supported pixel range");
            startIndex = window.startIndex;
            const nextItems = items.slice(window.startIndex, window.endIndex);
            topSpacer.style.height = `${window.offsetY}px`;
            bottomSpacer.style.height = `${Math.max(0, window.totalHeight - window.offsetY - nextItems.length * itemHeight)}px`;
            setVisibleItems(nextItems);
        };
        const onScroll = () => updateWindow();
        const onKeyDown = (event) => {
            if (event.target !== container) return;
            const raw = typeof eachProp === "function" ? eachProp() : eachProp;
            const total = Array.isArray(raw) ? raw.length : 0;
            const maxScroll = Math.max(0, Math.min(2147483647, total * itemHeight) - height);
            let nextScrollTop;
            switch (event.key) {
                case "ArrowDown": nextScrollTop = container.scrollTop + itemHeight; break;
                case "ArrowUp": nextScrollTop = container.scrollTop - itemHeight; break;
                case "PageDown": nextScrollTop = container.scrollTop + height; break;
                case "PageUp": nextScrollTop = container.scrollTop - height; break;
                case "Home": nextScrollTop = 0; break;
                case "End": nextScrollTop = maxScroll; break;
                default: return;
            }
            nextScrollTop = Math.max(0, Math.min(maxScroll, nextScrollTop));
            event.preventDefault();
            if (nextScrollTop === container.scrollTop) return;
            container.scrollTop = nextScrollTop;
            updateWindow();
        };
        container.addEventListener("scroll", onScroll, { passive: true });
        container.addEventListener("keydown", onKeyDown);
        effect(updateWindow);
        onCleanup(() => {
            container.removeEventListener("scroll", onScroll);
            container.removeEventListener("keydown", onKeyDown);
        });
        return container;
    }
    if (vnode.tag === Switch || vnode.__isSwitch) {
        const fallbackProp = vnode.props ? vnode.props.fallback : null;
        const childrenList = vnode.children || [];
        return render(() => {
            for (const child of childrenList) {
                if (!child || (child.tag !== Match && !child.__isMatch)) continue;
                const whenProp = child.props ? child.props.when : null;
                const cond = typeof whenProp === "function" ? whenProp() : Boolean(whenProp);
                if (cond) {
                    const matchChildren = child.children || [];
                    return matchChildren.length === 1 ? matchChildren[0] : matchChildren;
                }
            }
            return fallbackProp !== undefined ? fallbackProp : null;
        }, namespace);
    }
    if (vnode.tag === Match || vnode.__isMatch) {
        // Rendering a Match on its own would call Match again and recurse
        // until the stack runs out; only the Switch that reads it renders it.
        return document.createTextNode("");
    }
    if (vnode.tag === ErrorBoundary || vnode.__isErrorBoundary) {
        const fallbackProp = vnode.props ? vnode.props.fallback : null;
        const childrenList = vnode.children || [];
        const [error, setError] = signal(null);
        const boundary = (caught) => setError(caught);
        const boundaryRender = () => {
            const err = error();
            if (err) {
                if (typeof fallbackProp === "function") {
                    try {
                        return fallbackProp(err, () => setError(null));
                    } catch (e2) {
                        return String(err);
                    }
                }
                return fallbackProp !== undefined ? fallbackProp : String(err);
            }
            const prevBoundary = currentErrorBoundary;
            currentErrorBoundary = boundary;
            try {
                return childrenList.length === 1 ? childrenList[0] : childrenList;
            } catch (caught) {
                setError(caught);
                return null;
            } finally {
                currentErrorBoundary = prevBoundary;
            }
        };
        boundaryRender.__tyrusErrorBoundary = boundary;
        return render(boundaryRender, namespace);
    }
    if (vnode.tag === Suspense || vnode.__isSuspense) {
        const fallbackProp = vnode.props ? vnode.props.fallback : null;
        const childrenList = vnode.children || [];
        const [pendingCount, setPendingCount] = signal(0);
        const suspenseCtx = {
            active: true,
            add(promise) {
                const request = Promise.resolve(promise);
                if (!this.active) {
                    request.catch(() => {});
                    return;
                }
                setPendingCount(c => c + 1);
                const settle = () => {
                    if (this.active) setPendingCount(c => Math.max(0, c - 1));
                };
                request.then(settle, settle);
            }
        };

        const wrapper = slotElement("tyrus-suspense-slot", namespace);
        const contentContainer = slotElement("tyrus-suspense-content", namespace);
        const prevSuspense = currentSuspense;
        currentSuspense = suspenseCtx;
        let disposeContent = () => {};
        try {
            const rawChildren = childrenList.length === 1 ? childrenList[0] : childrenList;
            createRoot((dispose) => {
                disposeContent = dispose;
                contentContainer.appendChild(render(rawChildren, namespace));
            });
        } finally {
            currentSuspense = prevSuspense;
        }

        let visibleKind = "";
        let fallbackContainer = null;
        let disposeFallback = () => {};
        const clearFallback = () => {
            disposeFallback();
            disposeFallback = () => {};
            if (fallbackContainer) fallbackContainer.replaceChildren();
            fallbackContainer = null;
        };
        onCleanup(() => {
            suspenseCtx.active = false;
            clearFallback();
            disposeContent();
            contentContainer.replaceChildren();
            wrapper.replaceChildren();
        });

        effect(() => {
            if (pendingCount() > 0) {
                if (visibleKind === "fallback") return;
                if (visibleKind === "content") wrapper.replaceChildren();
                fallbackContainer = slotElement("tyrus-suspense-fallback", namespace);
                const fallbackNode = typeof fallbackProp === "function" ? fallbackProp() : fallbackProp;
                if (fallbackNode !== undefined && fallbackNode !== null) {
                    createRoot((dispose) => {
                        disposeFallback = dispose;
                        fallbackContainer.appendChild(render(fallbackNode, namespace));
                    });
                }
                wrapper.replaceChildren(fallbackContainer);
                visibleKind = "fallback";
            } else {
                if (visibleKind === "content") return;
                clearFallback();
                wrapper.replaceChildren(contentContainer);
                visibleKind = "content";
            }
        });
        return wrapper;
    }
    if (vnode.tag === Portal || vnode.__isPortal) {
        const mountTarget = vnode.props && vnode.props.mount;
        const target = mountTarget
            ? (typeof mountTarget === "string" ? document.querySelector(mountTarget) : mountTarget)
            : (typeof document !== "undefined" ? document.body : null);
        const container = document.createElement("div");
        container.className = "tyrus-portal";
        for (const child of vnode.children || []) {
            container.appendChild(render(child));
        }
        if (target) {
            target.appendChild(container);
        }
        const marker = document.createComment("tyrus-portal-marker");
        onCleanup(() => {
            if (container.parentNode) {
                container.parentNode.removeChild(container);
            }
        });
        return marker;
    }
    if (vnode.tag === Dynamic || vnode.__isDynamic) {
        const componentDescriptor = vnode.props && Object.getOwnPropertyDescriptor(vnode.props, "component");
        const isReactiveComponent = componentDescriptor && typeof componentDescriptor.get === "function";
        const compProp = isReactiveComponent ? null : componentDescriptor?.value;
        const restProps = Object.assign({}, vnode.props);
        delete restProps.component;
        const childrenList = vnode.children || [];
        return render(() => {
            const currentComponent = isReactiveComponent
                ? componentDescriptor.get.call(vnode.props)
                : compProp;
            const comp = isReactiveComponent
                ? currentComponent
                : typeof compProp === "function" && compProp.length === 0 && !compProp.prototype
                    ? compProp()
                    : compProp;
            if (typeof comp === "function") {
                return comp(restProps, childrenList);
            }
            if (typeof comp === "string") {
                return {
                    tag: comp,
                    props: restProps,
                    children: childrenList,
                    __isVNode: true,
                };
            }
            return null;
        }, namespace);
    }
    if (typeof vnode.tag === "function") {
        if (currentNestedComponentContext && currentComponentState) {
            return renderRetainedNestedComponent(vnode, namespace);
        }
        const componentOwner = createOwner(currentOwner);
        componentOwner.component = componentOwner;
        const prevOwner = currentOwner;
        const prev = currentEffect;
        const prevRouteOutlet = __tyrus_current_route_outlet;
        if (Object.prototype.hasOwnProperty.call(vnode, "__tyrusRouteOutlet")) {
            __tyrus_current_route_outlet = vnode.__tyrusRouteOutlet;
        }
        currentOwner = componentOwner;
        currentEffect = null;
        try {
            const nextVNode = vnode.tag(vnode.props, vnode.children);
            return render(nextVNode, namespace);
        } catch (thrown) {
            disposeOwner(componentOwner);
            if (currentErrorBoundary) {
                currentErrorBoundary(thrown);
                return document.createTextNode("");
            }
            throw thrown;
        } finally {
            currentEffect = prev;
            currentOwner = prevOwner;
            __tyrus_current_route_outlet = prevRouteOutlet;
        }
    }
    const tag = vnode.tag || "div";
    const isSvg = namespace !== null || tag === "svg";
    const dom = isSvg
        ? document.createElementNS(SVG_NAMESPACE, tag)
        : document.createElement(tag);
    for (const [key, value] of Object.entries(vnode.props)) {
        if (key === "ref" && typeof value === "function") {
            __tyrus_dom_unpatchable.add(dom);
            value(dom);
        } else if (key === "bind:value") {
            __tyrus_dom_unpatchable.add(dom);
            const read = typeof value === "function" ? value : null;
            const write = read && typeof read.set === "function" ? read.set : (typeof value === "function" ? value : null);
            if (read) {
                effect(() => {
                    const strVal = String(read() ?? "");
                    if (dom.value !== strVal) {
                        dom.value = strVal;
                    }
                });
            }
            if (write) {
                addOwnedEventListener(dom, "input", (e) => {
                    write(e.target.value);
                });
            }
        } else if (key === "bind:checked") {
            __tyrus_dom_unpatchable.add(dom);
            const read = typeof value === "function" ? value : null;
            const write = read && typeof read.set === "function" ? read.set : (typeof value === "function" ? value : null);
            if (read) {
                effect(() => {
                    dom.checked = Boolean(read());
                });
            }
            if (write) {
                addOwnedEventListener(dom, "change", (e) => {
                    write(e.target.checked);
                });
            }
        } else if (key.startsWith("on") && typeof value === "function") {
            const eventName = key.slice(2).toLowerCase();
            setOwnedDomHandler(dom, eventName, value, currentOwner, currentErrorBoundary, currentSuspense);
        } else if (typeof value === "function") {
            __tyrus_dom_unpatchable.add(dom);
            effect(() => {
                const val = value();
                if (key === "classList" && typeof val === "object" && val !== null) {
                    for (const [cls, enabled] of Object.entries(val)) {
                        dom.classList.toggle(cls, Boolean(enabled));
                    }
                } else if (key === "class" || key === "className") {
                    setDomClass(dom, val, isSvg);
                } else if (key === "style" && typeof val === "object") {
                    Object.assign(dom.style, val);
                } else if (key === "value") {
                    const strVal = String(val ?? "");
                    if (dom.value !== strVal) {
                        dom.value = strVal;
                    }
                } else if (key === "checked") {
                    dom.checked = Boolean(val);
                } else if (key === "disabled") {
                    dom.disabled = Boolean(val);
                } else if (typeof val === "boolean") {
                    if (val) dom.setAttribute(key, "");
                    else dom.removeAttribute(key);
                } else if (val !== null && val !== undefined) {
                    dom.setAttribute(key, String(val));
                } else {
                    dom.removeAttribute(key);
                }
            });
        } else if (key === "classList" && typeof value === "object" && value !== null) {
            for (const [cls, enabled] of Object.entries(value)) {
                dom.classList.toggle(cls, Boolean(enabled));
            }
        } else if (key === "class" || key === "className") {
            setDomClass(dom, value, isSvg);
        } else if (key === "style" && typeof value === "object") {
            Object.assign(dom.style, value);
        } else if (key === "value") {
            dom.value = String(value ?? "");
        } else if (key === "checked") {
            dom.checked = Boolean(value);
        } else if (key === "disabled") {
            dom.disabled = Boolean(value);
        } else if (typeof value === "boolean") {
            if (value) dom.setAttribute(key, "");
        } else if (value !== null && value !== undefined) {
            dom.setAttribute(key, String(value));
        }
    }
    let childNamespace = null;
    if (isSvg && tag !== "foreignObject") {
        childNamespace = SVG_TEXT_TAGS.has(tag) ? "svg-text" : "svg";
    }
    for (const child of vnode.children) {
        dom.appendChild(render(child, childNamespace));
    }
    return dom;
}

const __tyrus_mounted_roots = new WeakMap();

export function mount(selector, vnode) {
    const noop = () => {};
    if (typeof document === "undefined") {
        return noop;
    }
    const container = typeof selector === "string" ? document.querySelector(selector) : selector;
    if (!container) {
        console.error(`Tyrus Web: container '${selector}' not found`);
        return noop;
    }
    const previousDispose = __tyrus_mounted_roots.get(container);
    if (previousDispose) previousDispose();
    let disposeOwnerRoot = noop;
    let disposed = false;
    const unmount = () => {
        if (disposed) return;
        disposed = true;
        disposeOwnerRoot();
        if (__tyrus_mounted_roots.get(container) === unmount) {
            __tyrus_mounted_roots.delete(container);
            container.replaceChildren();
        }
    };
    try {
        const rootDispose = createRoot((disposeRoot) => {
            disposeOwnerRoot = disposeRoot;
            container.replaceChildren(render(vnode));
            return disposeRoot;
        });
        disposeOwnerRoot = rootDispose;
        __tyrus_mounted_roots.set(container, unmount);
        return unmount;
    } catch (error) {
        unmount();
        container.replaceChildren();
        throw error;
    }
}

// --- Tyrus Web Router Primitives ---
let __tyrus_router_base = "";

function __tyrus_normalize_router_base(base) {
    if (typeof base !== "string" || base.trim() === "") return "";
    const normalized = __tyrus_normalize_route_path(base);
    return normalized === "/" ? "" : normalized;
}

function __tyrus_strip_router_base(path) {
    const normalized = __tyrus_normalize_route_path(path);
    if (!__tyrus_router_base) return normalized;
    if (normalized === __tyrus_router_base) return "/";
    if (normalized.startsWith(__tyrus_router_base + "/")) {
        return normalized.slice(__tyrus_router_base.length) || "/";
    }
    return normalized;
}

function __tyrus_apply_router_base(to) {
    const value = String(to || "/");
    let suffixIndex = value.length;
    const queryIndex = value.indexOf("?");
    const hashIndex = value.indexOf("#");
    if (queryIndex >= 0) suffixIndex = Math.min(suffixIndex, queryIndex);
    if (hashIndex >= 0) suffixIndex = Math.min(suffixIndex, hashIndex);
    const path = __tyrus_normalize_route_path(value.slice(0, suffixIndex));
    const suffix = value.slice(suffixIndex);
    if (!__tyrus_router_base) return path + suffix;
    if (path === __tyrus_router_base || path.startsWith(__tyrus_router_base + "/")) {
        return path + suffix;
    }
    return __tyrus_router_base + (path === "/" ? "" : path) + suffix || __tyrus_router_base;
}

function __tyrus_get_current_path() {
    if (typeof window === "undefined") return "/";
    const hash = window.location.hash;
    if (hash && hash.startsWith("#/")) {
        return __tyrus_strip_router_base(hash.slice(1));
    }
    let p = window.location.pathname || "/";
    if (p.endsWith("/index.html")) {
        p = p.slice(0, -"/index.html".length) || "/";
    }
    return __tyrus_strip_router_base(p);
}

const [__tyrus_router_path, __tyrus_router_set_path] = signal(__tyrus_get_current_path());
const [__tyrus_router_params, __tyrus_router_set_params] = signal({});
const [__tyrus_router_outlet, __tyrus_router_set_outlet] = signal(null);
let __tyrus_current_route_outlet;

const __tyrus_router_owners = new Set();
let __tyrus_router_ownerless = false;
let __tyrus_router_listening = false;
function __tyrus_router_update() {
    __tyrus_router_set_path(__tyrus_get_current_path());
}
function __tyrus_attach_router_listeners() {
    if (__tyrus_router_listening || typeof window === "undefined") return;
    __tyrus_router_listening = true;
    window.addEventListener("popstate", __tyrus_router_update);
    window.addEventListener("hashchange", __tyrus_router_update);
}
function __tyrus_detach_router_listeners() {
    if (!__tyrus_router_listening || typeof window === "undefined") return;
    __tyrus_router_listening = false;
    window.removeEventListener("popstate", __tyrus_router_update);
    window.removeEventListener("hashchange", __tyrus_router_update);
}
function __tyrus_ensure_router() {
    if (typeof window === "undefined") return;
    const owner = currentOwner;
    if (!owner || owner.disposed) {
        if (__tyrus_router_ownerless) return;
        __tyrus_router_ownerless = true;
        __tyrus_attach_router_listeners();
        return;
    }
    if (__tyrus_router_owners.has(owner)) return;
    __tyrus_router_owners.add(owner);
    __tyrus_attach_router_listeners();
    owner.cleanups.push(() => {
        __tyrus_router_owners.delete(owner);
        if (__tyrus_router_owners.size === 0 && !__tyrus_router_ownerless) {
            __tyrus_detach_router_listeners();
            __tyrus_router_base = "";
        }
    });
}

export function navigate(to) {
    if (typeof window === "undefined") return;
    const destination = __tyrus_apply_router_base(to);
    const isHashMode = window.location.hash.startsWith("#/") || window.location.protocol === "file:";
    if (isHashMode) {
        window.location.hash = "#" + destination;
    } else {
        const current = window.location.pathname + window.location.search + window.location.hash;
        if (current !== destination) {
            window.history.pushState({}, "", destination);
        }
    }
    __tyrus_router_set_path(__tyrus_strip_router_base(destination));
}

const __tyrus_route_params_methods = {
    get: (values, key) => Object.prototype.hasOwnProperty.call(values, key) ? values[key] : undefined,
    has: (values, key) => Object.prototype.hasOwnProperty.call(values, key),
    keys: (values) => Object.keys(values),
    values: (values) => Object.values(values),
    entries: (values) => Object.entries(values),
};

// Route parameters are typed as `Record<string, string>`: they answer both indexing and the map
// methods, and every read goes through `read`, so a reactive computation subscribes to it.
function __tyrus_route_params_view(read) {
    return new Proxy({}, {
        get(_target, key) {
            const values = read() || {};
            if (key === "size") return Object.keys(values).length;
            if (typeof key === "string" && Object.prototype.hasOwnProperty.call(__tyrus_route_params_methods, key)) {
                return (...args) => __tyrus_route_params_methods[key](values, ...args);
            }
            return typeof key === "string" && Object.prototype.hasOwnProperty.call(values, key) ? values[key] : undefined;
        },
        has(_target, key) {
            return Object.prototype.hasOwnProperty.call(read() || {}, key);
        },
        ownKeys() {
            return Reflect.ownKeys(read() || {});
        },
        getOwnPropertyDescriptor(_target, key) {
            const values = read() || {};
            if (!Object.prototype.hasOwnProperty.call(values, key)) return undefined;
            return { value: values[key], enumerable: true, configurable: true };
        },
    });
}

export function params() {
    return __tyrus_route_params_view(__tyrus_router_params);
}

export function location() {
    const browser = () => (typeof window !== "undefined" ? window.location : null);
    return {
        get pathname() {
            return __tyrus_router_path();
        },
        search: () => {
            __tyrus_router_path();
            return browser() ? browser().search : "";
        },
        hash: () => {
            __tyrus_router_path();
            return browser() ? browser().hash : "";
        },
    };
}

export const useParams = params;
export const useLocation = location;

function __tyrus_match_path(pattern, pathname) {
    const normPattern = __tyrus_normalize_route_path(pattern);
    const normPath = __tyrus_normalize_route_path(pathname);
    if (normPattern === normPath) return {};

    const pSegs = normPattern.split("/").filter(Boolean);
    const aSegs = normPath.split("/").filter(Boolean);
    const wildcardIndex = pSegs.indexOf("*");
    if (wildcardIndex >= 0 && wildcardIndex !== pSegs.length - 1) return null;
    const fixedLength = wildcardIndex >= 0 ? wildcardIndex : pSegs.length;
    if (wildcardIndex >= 0 ? aSegs.length < fixedLength : aSegs.length !== fixedLength) return null;

    const params = {};
    for (let i = 0; i < fixedLength; i++) {
        const p = pSegs[i];
        const a = aSegs[i];
        if (p.startsWith(":")) {
            try {
                params[p.slice(1)] = decodeURIComponent(a);
            } catch (_) {
                return null;
            }
        } else if (p === "*") {
            return params;
        } else if (p !== a) {
            return null;
        }
    }
    if (wildcardIndex >= 0) {
        try {
            params["*"] = aSegs.slice(wildcardIndex).map(decodeURIComponent).join("/");
        } catch (_) {
            return null;
        }
    }
    return params;
}

function __tyrus_normalize_route_path(path) {
    if (typeof path !== "string" || path.length === 0) return "/";
    const queryIndex = path.indexOf("?");
    const hashIndex = path.indexOf("#");
    let end = path.length;
    if (queryIndex >= 0) end = Math.min(end, queryIndex);
    if (hashIndex >= 0) end = Math.min(end, hashIndex);
    const pathname = path.slice(0, end) || "/";
    const normalized = "/" + pathname.split("/").filter(Boolean).join("/");
    return normalized.length > 1 ? normalized.replace(/\/+$/, "") : normalized;
}

export function Router(props, children) {
    if (props && typeof props.base === "string") {
        __tyrus_router_base = __tyrus_normalize_router_base(props.base);
        __tyrus_router_set_path(__tyrus_get_current_path());
    } else if (__tyrus_router_owners.size === 0 && !__tyrus_router_ownerless) {
        __tyrus_router_base = "";
        __tyrus_router_set_path(__tyrus_get_current_path());
    }
    __tyrus_ensure_router();
    return h("div", { class: "tyrus-router" }, ...(children || []));
}

export function Route(props, children) {
    return {
        tag: Route,
        props: props || {},
        children: children || [],
        __isVNode: true,
        __isRoute: true,
        path: props ? props.path : "",
        component: props ? (props.component || props.element) : null,
    };
}

function __tyrus_build_route_tree(rawList, parentPath = "") {
    const list = (rawList || []).flat(Infinity).filter(c => c && (c.__isRoute || (c.props && c.props.path !== undefined)));
    let result = [];
    for (const r of list) {
        let p = r.path || (r.props ? r.props.path : "") || "";
        if (parentPath && !p.startsWith("/")) {
            p = parentPath.replace(/\/+$/, "") + "/" + p;
        }
        const comp = r.component || (r.props ? (r.props.component || r.props.element) : null);
        if (typeof comp === "function" && typeof comp.__tyrusPrefetch === "function"
            && !__tyrus_route_prefetchers.some(route => route.path === p && route.prefetch === comp.__tyrusPrefetch)) {
            __tyrus_route_prefetchers.push({ path: p, prefetch: comp.__tyrusPrefetch });
        }
        const childList = (r.children || []).flat(Infinity).filter(c => c && (c.__isRoute || (c.props && c.props.path !== undefined)));
        const childRoutes = childList.length > 0 ? __tyrus_build_route_tree(childList, p) : [];
        result.push({
            path: p,
            component: comp,
            childRoutes,
            rawChildren: r.children || [],
        });
    }
    return result;
}

export function Routes(props, children) {
    const routes = __tyrus_build_route_tree(children);

    return () => {
        const current = __tyrus_router_path();
        const chain = __tyrus_find_route_chain(routes, current);
        if (!chain) {
            __tyrus_router_set_outlet(null);
            __tyrus_router_set_params({});
            return h("div", { class: "tyrus-route-404" }, "Page Not Found");
        }

        const mergedParams = Object.assign({}, ...chain.map(entry => entry.params));
        __tyrus_router_set_params(mergedParams);
        const outlet = __tyrus_build_route_vnode(chain, 0, {});
        __tyrus_router_set_outlet(outlet);
        return outlet;
    };
}

function __tyrus_find_route_chain(routes, pathname) {
    for (const route of routes || []) {
        const children = route.childRoutes || [];
        const childChain = children.length > 0 ? __tyrus_find_route_chain(children, pathname) : null;
        if (childChain) {
            const prefixParams = __tyrus_match_path(route.path + "/*", pathname);
            const routeParams = prefixParams === null ? {} : prefixParams;
            delete routeParams["*"];
            return [{ route, params: routeParams }, ...childChain];
        }
        const params = __tyrus_match_path(route.path, pathname);
        if (params !== null) return [{ route, params }];
    }
    return null;
}

function __tyrus_build_route_vnode(chain, index, inheritedParams) {
    if (index >= chain.length) return null;
    const entry = chain[index];
    const route = entry.route;
    const params = Object.assign({}, inheritedParams, entry.params);
    const nested = __tyrus_build_route_vnode(chain, index + 1, params);
    if (typeof route.component === "function") {
        return {
            tag: route.component,
            props: { params: __tyrus_route_params_view(() => params) },
            children: [],
            __isVNode: true,
            __tyrusRouteOutlet: nested,
        };
    }
    if (route.component && route.component.__isVNode) {
        return { ...route.component, __tyrusRouteOutlet: nested };
    }
    if (route.rawChildren && route.rawChildren.length > 0) {
        return {
            tag: "div",
            props: { class: "tyrus-route-outlet" },
            children: route.rawChildren,
            __isVNode: true,
            __tyrusRouteOutlet: nested,
        };
    }
    return nested || h("div", null);
}

function __tyrus_link_destination(to) {
    if (typeof window === "undefined") return null;
    const value = String(to || "");
    if (!value || value === "#" || value.startsWith("#")) return null;
    let url;
    try {
        url = new URL(value, window.location.href);
    } catch (_) {
        return null;
    }
    const protocol = window.location.protocol;
    if (url.protocol !== protocol || url.origin !== window.location.origin) return null;
    if (protocol !== "http:" && protocol !== "https:" && protocol !== "file:") return null;
    return `${url.pathname}${url.search}${url.hash}`;
}

function __tyrus_link_href(to) {
    const destination = __tyrus_link_destination(to);
    if (!destination) return String(to || "#");
    const isHashMode = window.location.hash.startsWith("#/") || window.location.protocol === "file:";
    const basedDestination = __tyrus_apply_router_base(destination);
    if (isHashMode) return `#${basedDestination}`;
    return __tyrus_router_base ? basedDestination : String(to);
}

const __tyrus_route_prefetchers = [];
function __tyrus_prefetch_route(to) {
    const destination = __tyrus_link_destination(to);
    if (!destination) return;
    const path = __tyrus_strip_router_base(destination);
    for (const route of __tyrus_route_prefetchers) {
        if (__tyrus_match_path(route.path, path) !== null) route.prefetch();
    }
}

function __tyrus_link_anchor_props(props, classValue, onClick) {
    const output = { ...(props || {}) };
    for (const key of ["to", "className", "activeClass", "exact", "children"]) delete output[key];
    output.href = __tyrus_link_href(props && props.to);
    output.class = classValue;
    output.onClick = onClick;
    if (String(output.target || "").toLowerCase() === "_blank") {
        const rel = new Set(String(output.rel || "").toLowerCase().split(/\s+/).filter(Boolean));
        rel.delete("opener");
        rel.add("noopener");
        output.rel = Array.from(rel).join(" ");
    }
    return output;
}

function __tyrus_handle_link_click(props, event) {
    if (props && typeof props.onClick === "function") props.onClick(event);
    if (!event || event.defaultPrevented) return;
    if (event.button !== undefined && event.button !== 0) return;
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    const target = String((props && props.target) || "").toLowerCase();
    if (target && target !== "_self") return;
    if (props && props.download !== undefined && props.download !== null && props.download !== false) return;
    const destination = __tyrus_link_destination(props && props.to);
    if (!destination) return;

    if (window.location.protocol !== "file:") {
        const targetUrl = new URL(destination, window.location.href);
        if (targetUrl.pathname === window.location.pathname
            && targetUrl.search === window.location.search
            && targetUrl.hash !== window.location.hash) return;
    }
    if (typeof event.preventDefault === "function") event.preventDefault();
    navigate(destination);
}

export function Link(props, children) {
    const linkProps = __tyrus_link_anchor_props(props, (props && (props.class || props.className)) || "", (event) => __tyrus_handle_link_click(props, event));
    delete linkProps.prefetch;
    if (props && (props.prefetch === true)) {
        const prefetchOnIntent = (event) => {
            const handler = event && event.type === "focus" ? props.onFocus : props.onPointerEnter;
            if (typeof handler === "function") handler(event);
            if (!event || !event.defaultPrevented) __tyrus_prefetch_route(props.to);
        };
        linkProps.onPointerEnter = prefetchOnIntent;
        linkProps.onFocus = prefetchOnIntent;
    }
    return h("a", linkProps, ...(children || []));
}

export function NavLink(props, children) {
    const to = (props && props.to) || "/";
    const baseClass = (props && (props.class || props.className)) || "";
    const activeClass = (props && props.activeClass) || "active";
    const exact = Boolean(props && props.exact);
    const isActive = () => {
        const current = __tyrus_normalize_route_path(__tyrus_router_path());
        const target = __tyrus_normalize_route_path(to);
        return exact || target === "/"
            ? current === target
            : current === target || current.startsWith(target + "/");
    };
    const reactiveClass = () => {
        const base = typeof baseClass === "function" ? baseClass() : baseClass;
        return isActive() ? (base ? `${base} ${activeClass}` : activeClass) : base;
    };
    const reactiveAriaCurrent = () => isActive() ? ((props && props["aria-current"]) || "page") : null;
    const linkProps = __tyrus_link_anchor_props(props, reactiveClass, (event) => __tyrus_handle_link_click(props, event));
    delete linkProps.prefetch;
    if (props && props.prefetch === true) {
        const prefetchOnIntent = (event) => {
            const handler = event && event.type === "focus" ? props.onFocus : props.onPointerEnter;
            if (typeof handler === "function") handler(event);
            if (!event || !event.defaultPrevented) __tyrus_prefetch_route(props.to);
        };
        linkProps.onPointerEnter = prefetchOnIntent;
        linkProps.onFocus = prefetchOnIntent;
    }
    linkProps["aria-current"] = reactiveAriaCurrent;
    return h("a", linkProps, ...(children || []));
}

export function Outlet(props, children) {
    return () => {
        const nested = __tyrus_current_route_outlet === undefined
            ? __tyrus_router_outlet()
            : __tyrus_current_route_outlet;
        if (nested) {
            return nested;
        }
        return h("div", { class: "tyrus-outlet" }, ...(children || []));
    };
}

export function Portal(props, children) {
    const flatChildren = (children || []).flat(Infinity).filter(c => c !== null && c !== undefined && c !== false);
    return {
        tag: Portal,
        props: props || {},
        children: flatChildren,
        __isVNode: true,
        __isPortal: true,
    };
}

function __tyrus_resolve_dynamic_component(props) {
    const descriptor = props && Object.getOwnPropertyDescriptor(props, "component");
    if (descriptor && typeof descriptor.get === "function") return descriptor.get.call(props);
    const component = descriptor ? descriptor.value : null;
    return typeof component === "function" && component.length === 0 && !component.prototype
        ? component()
        : component;
}

export function Dynamic(props, children) {
    const flatChildren = (children || []).flat(Infinity).filter(c => c !== null && c !== undefined && c !== false);
    return {
        tag: Dynamic,
        props: props || {},
        children: flatChildren,
        __isVNode: true,
        __isDynamic: true,
    };
}

export async function loadWasm(url, customImports = {}) {
    if (typeof url !== "string" || url.length === 0) {
        return __tyrusWebErr({ code: "ERR_WEB_WASM_INVALID_URL", message: "A non-empty WebAssembly URL is required." });
    }
    if (typeof fetch !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_WASM_UNSUPPORTED", message: "This browser does not support fetch." });
    }
    if (typeof WebAssembly === "undefined" || typeof WebAssembly.instantiate !== "function") {
        return __tyrusWebErr({ code: "ERR_WEB_WASM_UNSUPPORTED", message: "This browser does not support WebAssembly." });
    }
    let resolvedUrl = url;
    if (!resolvedUrl.startsWith("http://") && !resolvedUrl.startsWith("https://") && !resolvedUrl.startsWith("/")) {
        if (resolvedUrl.startsWith("./")) {
            resolvedUrl = "/" + resolvedUrl.slice(2);
        } else if (!resolvedUrl.startsWith("../")) {
            resolvedUrl = "/public/wasm/" + (resolvedUrl.endsWith(".wasm") ? resolvedUrl : resolvedUrl + ".wasm");
        }
    }
    try {
        const defaultImports = {
            ...customImports,
            env: {
                tyrus_panic: (msg, line, col) => {
                    console.error("Tyrus WebAssembly panic at line", line, "col", col);
                    throw new Error("Tyrus WebAssembly panic");
                },
                ...(customImports.env || {}),
            },
        };
        const response = await fetch(resolvedUrl);
        if (!response || response.ok === false) {
            const status = response && Number.isFinite(response.status) ? response.status : 0;
            return __tyrusWebErr({ code: "ERR_WEB_WASM_HTTP_ERROR", message: `WebAssembly request failed with HTTP status ${status}.` });
        }
        const bytes = await response.arrayBuffer();
        const { instance } = await WebAssembly.instantiate(bytes, defaultImports);
        const raw = instance.exports;
        const clean = { ...raw };
        for (const key of Object.keys(raw)) {
            const match = key.match(/^__tyrus_module_\d+_(.+)$/);
            if (match) {
                clean[match[1]] = raw[key];
            }
        }
        return __tyrusWebOk(clean);
    } catch (error) {
        const code = __tyrusWebErrorName(error) === "AbortError"
            ? "ERR_WEB_WASM_ABORTED"
            : error instanceof WebAssembly.CompileError || error instanceof WebAssembly.LinkError || error instanceof WebAssembly.RuntimeError
                ? "ERR_WEB_WASM_INSTANTIATION_FAILED"
                : "ERR_WEB_WASM_FETCH_FAILED";
        return __tyrusWebErr({ code, message: __tyrusWebErrorMessage(error) });
    }
}

export const __tyrus_web_signal_new = signal;
export const __tyrus_web_signal_get = (s) => (typeof s === "function" ? s() : s);
export const __tyrus_web_signal_set = (s, v) => (typeof s.set === "function" ? s.set(v) : (typeof s === "function" ? s(v) : v));
export const __tyrus_web_set_signal_value = setSignalValue;
export const __tyrus_web_mount = mount;
export const __tyrus_web_effect = effect;
export const __tyrus_web_on_mount = onMount;
export const __tyrus_web_on_cleanup = onCleanup;
export const __tyrus_web_computed = computed;
export const __tyrus_web_unsafe_raw_html = rawHtml;
export const __tyrus_web_sanitize_html = sanitizeHtml;
export const __tyrus_web_escape_html_to_safe_html = escapeHtmlToSafeHtml;
export const __tyrus_web_navigate = navigate;
export const __tyrus_web_params = params;
export const __tyrus_web_location = location;
export const __tyrus_web_use_params = useParams;
export const __tyrus_web_use_location = useLocation;
export const __tyrus_web_load_wasm = loadWasm;
export const __tyrus_web_set_interval = setInterval;
export const __tyrus_web_clear_interval = clearInterval;
export const __tyrus_web_set_timeout = setTimeout;
export const __tyrus_web_clear_timeout = clearTimeout;
export const __tyrus_web_set_title = setTitle;
export const __tyrus_web_batch = batch;
export const __tyrus_web_get_storage_item = getStorageItem;
export const __tyrus_web_set_storage_item = setStorageItem;
export const __tyrus_web_remove_storage_item = removeStorageItem;
export const __tyrus_web_clear_storage = clearStorage;
export const __tyrus_web_fetch_json = fetchJson;
export const __tyrus_web_post_json = postJson;
export const __tyrus_web_Suspense = Suspense;
export const __tyrus_web_resource = resource;
export const __tyrus_web_transition = transition;
export const __tyrus_web_start_transition = startTransition;
export const __tyrus_web_render_to_string = renderToString;
export const __tyrus_web_untrack = untrack;
export const __tyrus_web_Portal = Portal;
export const __tyrus_web_portal = Portal;
export const __tyrus_web_Dynamic = Dynamic;
export const __tyrus_web_dynamic = Dynamic;
export const __tyrus_web_create_root = createRoot;
export const __tyrus_web_get_session_item = getSessionItem;
export const __tyrus_web_set_session_item = setSessionItem;
export const __tyrus_web_remove_session_item = removeSessionItem;
export const __tyrus_web_clear_session = clearSession;
export const __tyrus_web_set_meta = setMeta;
export const __tyrus_web_get_cookie = getCookie;
export const __tyrus_web_set_cookie = setCookie;
export const __tyrus_web_remove_cookie = removeCookie;
export const __tyrus_web_clipboard_write_text = clipboardWriteText;
export const __tyrus_web_clipboard_read_text = clipboardReadText;
export const __tyrus_web_request_animation_frame = requestAnimationFrame;
export const __tyrus_web_cancel_animation_frame = cancelAnimationFrame;
export const __tyrus_web_performance_now = performanceNow;
export const __tyrus_web_scroll_to = scrollTo;
export const __tyrus_web_scroll_by = scrollBy;
export const __tyrus_web_is_online = isOnline;
export const __tyrus_web_vibrate = vibrate;
export const __tyrus_web_prefers_color_scheme = prefersColorScheme;
export const __tyrus_web_prefers_reduced_motion = prefersReducedMotion;
export const __tyrus_web_set_css_variable = setCssVariable;
export const __tyrus_web_get_css_variable = getCssVariable;
export const __tyrus_web_request_fullscreen = requestFullscreen;
export const __tyrus_web_exit_fullscreen = exitFullscreen;
export const __tyrus_web_is_fullscreen = isFullscreen;
export const __tyrus_web_request_idle_callback = requestIdleCallback;
export const __tyrus_web_cancel_idle_callback = cancelIdleCallback;
export const __tyrus_web_speak = speak;
export const __tyrus_web_cancel_speech = cancelSpeech;
export const __tyrus_web_share = share;
export const __tyrus_web_can_share = canShare;
export const __tyrus_web_request_notification_permission = requestNotificationPermission;
export const __tyrus_web_show_notification = showNotification;
export const __tyrus_web_set_app_badge = setAppBadge;
export const __tyrus_web_clear_app_badge = clearAppBadge;
export const __tyrus_web_window_width = windowWidth;
export const __tyrus_web_window_height = windowHeight;
export const __tyrus_web_window_scroll_x = windowScrollX;
export const __tyrus_web_window_scroll_y = windowScrollY;
export const __tyrus_web_get_current_position = getCurrentPosition;
export const __tyrus_web_get_battery = getBattery;
export const __tyrus_web_request_wake_lock = requestWakeLock;
export const __tyrus_web_release_wake_lock = releaseWakeLock;
export const __tyrus_web_broadcast_post = broadcastPost;
export const __tyrus_web_broadcast_subscribe = broadcastSubscribe;
export const __tyrus_web_register_service_worker = registerServiceWorker;
export const __tyrus_web_unregister_service_worker = unregisterServiceWorker;
export const __tyrus_web_announce = announce;
export const __tyrus_web_create_intersection_observer = createIntersectionObserver;
export const __tyrus_web_create_resize_observer = createResizeObserver;
export const __tyrus_web_get_screen_info = getScreenInfo;
export const __tyrus_web_get_network_info = getNetworkInfo;
export const __tyrus_web_get_user_agent = getUserAgent;
export const __tyrus_web_get_language = getLanguage;
export const __tyrus_web_is_document_visible = isDocumentVisible;
export const __tyrus_web_is_document_focused = isDocumentFocused;
export const __tyrus_web_history_back = historyBack;
export const __tyrus_web_history_forward = historyForward;
export const __tyrus_web_history_go = historyGo;
export const __tyrus_web_reload_page = reloadPage;
export const __tyrus_web_focus = focus;
export const __tyrus_web_blur = blur;
export const __tyrus_web_download_file = downloadFile;
export const __tyrus_web_print_page = printPage;
export const __tyrus_web_beep = beep;
export const __tyrus_web_on_shortcut = onShortcut;
export const __tyrus_web_idb_set = idbSet;
export const __tyrus_web_idb_get = idbGet;
export const __tyrus_web_idb_delete = idbDelete;
export const __tyrus_web_idb_clear = idbClear;
export const __tyrus_web_watch_position = watchPosition;
export const __tyrus_web_clear_watch = clearWatch;
export const __tyrus_web_create_websocket = createWebSocket;
export const __tyrus_web_create_event_source = createEventSource;
export const __tyrus_web_create_worker = createWorker;
export const __tyrus_web_create_mutation_observer = createMutationObserver;
export const __tyrus_web_get_user_media = getUserMedia;
export const __tyrus_web_get_display_media = getDisplayMedia;
export const __tyrus_web_cache_put = cachePut;
export const __tyrus_web_cache_match = cacheMatch;
export const __tyrus_web_cache_delete = cacheDelete;
export const __tyrus_web_create_context = createContext;
export const __tyrus_web_create_store = createStore;
export const __tyrus_web_window_size = windowSize;
export const __tyrus_web_window_scroll = windowScroll;
export const __tyrus_web_in_viewport = inViewport;
export const __tyrus_web_scroll_into_view = scrollIntoView;
export const __tyrus_web_crypto_random_uuid = cryptoRandomUUID;
export const __tyrus_web_query_permission = queryPermission;
export const __tyrus_web_device_orientation = deviceOrientation;
export const __tyrus_web_device_motion = deviceMotion;
export const __tyrus_web_get_search_param = getSearchParam;
export const __tyrus_web_set_search_param = setSearchParam;
export const __tyrus_web_get_hash = getHash;
export const __tyrus_web_set_hash = setHash;
export const __tyrus_web_measure_text = measureText;
export const __tyrus_web_fetch_text = fetchText;
export const __tyrus_web_put_json = putJson;
export const __tyrus_web_patch_json = patchJson;
export const __tyrus_web_delete_json = deleteJson;
export const __tyrus_web_base64_encode = base64Encode;
export const __tyrus_web_base64_decode = base64Decode;
export const __tyrus_web_encode_uri = encodeUri;
export const __tyrus_web_decode_uri = decodeUri;
export const __tyrus_web_create_blob_url = createBlobUrl;
export const __tyrus_web_revoke_blob_url = revokeBlobUrl;
export const __tyrus_web_on_visibility_change = onVisibilityChange;
export const __tyrus_web_on_online_change = onOnlineChange;
export const __tyrus_web_canvas_to_data_url = canvasToDataUrl;
export const __tyrus_web_get_selection_text = getSelectionText;
export const __tyrus_web_clear_selection = clearSelection;
export const __tyrus_web_reset_form = resetForm;
export const __tyrus_web_get_hardware_concurrency = getHardwareConcurrency;
export const __tyrus_web_get_device_memory = getDeviceMemory;
export const __tyrus_web_supports_css = supportsCss;
export const __tyrus_web_get_storage_estimate = getStorageEstimate;
export const __tyrus_web_is_storage_persisted = isStoragePersisted;
export const __tyrus_web_request_storage_persistence = requestStoragePersistence;
export const __tyrus_web_get_element_rect = getElementRect;
export const __tyrus_web_animate_element = animateElement;
export const __tyrus_web_get_speech_voices = getSpeechVoices;
export const __tyrus_web_get_screen_orientation = getScreenOrientation;
export const __tyrus_web_lock_screen_orientation = lockScreenOrientation;
export const __tyrus_web_unlock_screen_orientation = unlockScreenOrientation;
export const __tyrus_web_copy_to_clipboard = copyToClipboard;
export const __tyrus_web_read_from_clipboard = readFromClipboard;
export const __tyrus_web_watch = watch;
export const __tyrus_web_create_previous = createPrevious;
export const __tyrus_web_add_class = addClass;
export const __tyrus_web_remove_class = removeClass;
export const __tyrus_web_toggle_class = toggleClass;
export const __tyrus_web_has_class = hasClass;
export const __tyrus_web_get_element_text = getElementText;
export const __tyrus_web_set_element_text = setElementText;
export const __tyrus_web_get_element_value = getElementValue;
export const __tyrus_web_set_element_value = setElementValue;
export const __tyrus_web_get_element_attribute = getElementAttribute;
export const __tyrus_web_set_element_attribute = setElementAttribute;
export const __tyrus_web_remove_element_attribute = removeElementAttribute;
export const __tyrus_web_has_element_attribute = hasElementAttribute;
export const __tyrus_web_get_form_data = getFormData;
export const __tyrus_web_serialize_form = serializeForm;
export const __tyrus_web_play_tone = playTone;
export const __tyrus_web_performance_mark = performanceMark;
export const __tyrus_web_performance_measure = performanceMeasure;
export const __tyrus_web_clear_performance_marks = clearPerformanceMarks;
export const __tyrus_web_clear_performance_measures = clearPerformanceMeasures;
export const __tyrus_web_calculate_virtual_window = calculateVirtualWindow;
export const __tyrus_web_build_url = buildUrl;
export const __tyrus_web_match_route = matchRoute;
export const __tyrus_web_set_element_style = setElementStyle;
export const __tyrus_web_get_element_style = getElementStyle;
export const __tyrus_web_insert_html = insertHtml;
export const __tyrus_web_remove_element = removeElement;
export const __tyrus_web_crypto_digest = cryptoDigest;
export const __tyrus_web_crypto_random_bytes = cryptoRandomBytes;
export const __tyrus_web_format_number = formatNumber;
export const __tyrus_web_format_date_time = formatDateTime;
export const __tyrus_web_format_date = formatDate;
export const __tyrus_web_current_date = currentDate;
export const __tyrus_web_query_element = queryElement;
export const __tyrus_web_read_file_as_text = readFileAsText;
export const __tyrus_web_read_file_as_data_url = readFileAsDataUrl;
export const __tyrus_web_format_relative_time = formatRelativeTime;
export const __tyrus_web_get_device_pixel_ratio = getDevicePixelRatio;
export const __tyrus_web_is_touch_device = isTouchDevice;
export const __tyrus_web_idb_get_all_keys = idbGetAllKeys;
export const __tyrus_web_idb_count = idbCount;
export const __tyrus_web_compress_string = compressString;
export const __tyrus_web_decompress_string = decompressString;
export const __tyrus_web_request_pointer_lock = requestPointerLock;
export const __tyrus_web_exit_pointer_lock = exitPointerLock;
export const __tyrus_web_is_pointer_locked = isPointerLocked;
export const __tyrus_web_get_gamepad_count = getGamepadCount;
export const __tyrus_web_scroll_to_element = scrollToElement;
export const __tyrus_web_encode_uri_component = encodeUriComponent;
export const __tyrus_web_decode_uri_component = decodeUriComponent;
export const __tyrus_web_get_referrer = getReferrer;
export const __tyrus_web_sleep = sleep;
export const __tyrus_web_play_audio = playAudio;
export const __tyrus_web_scroll_to_top = scrollToTop;
export const __tyrus_web_scroll_to_bottom = scrollToBottom;
export const __tyrus_web_set_document_favicon = setDocumentFavicon;
export const __tyrus_web_get_connection_effective_type = getConnectionEffectiveType;
export const __tyrus_web_get_connection_save_data = getConnectionSaveData;
export const __tyrus_web_is_webgl_supported = isWebGlSupported;
export const __tyrus_web_is_webgpu_supported = isWebGpuSupported;
export const __tyrus_web_is_wasm_supported = isWasmSupported;
export const __tyrus_web_is_service_worker_supported = isServiceWorkerSupported;
export const __tyrus_web_is_web_audio_supported = isWebAudioSupported;
export const __tyrus_web_is_indexed_db_supported = isIndexedDbSupported;
export const __tyrus_web_is_local_storage_supported = isLocalStorageSupported;
export const __tyrus_web_is_session_storage_supported = isSessionStorageSupported;
export const __tyrus_web_is_notifications_supported = isNotificationsSupported;
export const __tyrus_web_is_geolocation_supported = isGeolocationSupported;
export const __tyrus_web_on_click_outside = onClickOutside;
export const __tyrus_web_on_hover = onHover;
export const __tyrus_web_create_infinite_scroll = createInfiniteScroll;
export const __tyrus_web_escape_html = escapeHtml;
export const __tyrus_web_unescape_html = unescapeHtml;
export const __tyrus_web_strip_html = stripHtml;
export const __tyrus_web_truncate = truncate;
export const __tyrus_web_slugify = slugify;
export const __tyrus_web_hex_to_rgb = hexToRgb;
export const __tyrus_web_rgb_to_hex = rgbToHex;
export const __tyrus_web_is_dark_color = isDarkColor;
export const __tyrus_web_adjust_brightness = adjustBrightness;
export const __tyrus_web_download_blob = downloadBlob;
export const __tyrus_web_set_element_styles = setElementStyles;
export const __tyrus_web_get_element_scroll = getElementScroll;
export const __tyrus_web_set_element_scroll = setElementScroll;
export const __tyrus_web_is_picture_in_picture_supported = isPictureInPictureSupported;
export const __tyrus_web_is_picture_in_picture_active = isPictureInPictureActive;
export const __tyrus_web_copy_element_text = copyElementText;
export const __tyrus_web_stop_all_audio = stopAllAudio;
export const __tyrus_web_create_spring = createSpring;
export const __tyrus_web_create_tween = createTween;
export const __tyrus_web_create_draggable = createDraggable;
export const __tyrus_web_create_swipe = createSwipe;
export const __tyrus_web_create_focus_trap = createFocusTrap;
export const __tyrus_web_create_floating = createFloating;
export const __tyrus_web_lock_scroll = lockScroll;
export const __tyrus_web_unlock_scroll = unlockScroll;
export const __tyrus_web_measure_element = measureElement;
export const __tyrus_web_get_audio_frequency_data = getAudioFrequencyData;
export const __tyrus_web_get_network_type = getNetworkType;
export const __tyrus_web_create_history_state = createHistoryState;
export const __tyrus_web_create_pinch_zoom = createPinchZoom;
export const __tyrus_web_create_hotkeys = createHotkeys;
export const __tyrus_web_create_fps = createFps;
export const __tyrus_web_create_idle_timer = createIdleTimer;
export const __tyrus_web_create_long_press = createLongPress;
export const __tyrus_web_create_page_leave = createPageLeave;
export const __tyrus_web_create_sound = createSound;
export const __tyrus_web_is_prerender = isPrerender;
export const __tyrus_web_get_preferred_languages = getPreferredLanguages;
export const __tyrus_web_create_signal_history = createSignalHistory;
export const __tyrus_web_create_tilt = createTilt;
export const __tyrus_web_create_ripple = createRipple;
export const __tyrus_web_create_audio_oscillator = createAudioOscillator;
export const __tyrus_web_prefetch_on_hover = prefetchOnHover;
export const __tyrus_web_create_interaction_telemetry = createInteractionTelemetry;
export const __tyrus_web_create_canvas_recorder = createCanvasRecorder;
export const __tyrus_web_create_adaptive_rate = createAdaptiveRate;
export const __tyrus_web_is_low_power_mode = isLowPowerMode;
export const __tyrus_web_crypto_hmac_sha256 = cryptoHmacSha256;
export const __tyrus_web_secure_erase = secureErase;
export const __tyrus_web_compute_metrics = computeMetrics;
export const __tyrus_web_create_synced_store = createSyncedStore;
export const __tyrus_web_serialize_signal_snapshot = serializeSignalSnapshot;
export const __tyrus_web_restore_signal_snapshot = restoreSignalSnapshot;
export const __tyrus_web_create_scroll_progress = createScrollProgress;
export const __tyrus_web_create_machine = createMachine;
export const __tyrus_web_create_form = createForm;
export const __tyrus_web_create_field_validator = createFieldValidator;
export const __tyrus_web_create_sortable_list = createSortableList;
export const __tyrus_web_create_keyframe_animation = createKeyframeAnimation;
export const __tyrus_web_create_pan_zoom = createPanZoom;
export const __tyrus_web_create_peer_connection = createPeerConnection;
export const __tyrus_web_get_device_heading = getDeviceHeading;
export const __tyrus_web_calculate_geo_distance = calculateGeoDistance;
export const __tyrus_web_create_file_drop_zone = createFileDropZone;
export const __tyrus_web_clipboard_write_blob = clipboardWriteBlob;
export const __tyrus_web_take_photo = takePhoto;
export const __tyrus_web_get_audio_input_volume = getAudioInputVolume;
export const __tyrus_web_create_audio_input_meter = createAudioInputMeter;
export const __tyrus_web_stop_audio_input_meter = stopAudioInputMeter;
export const __tyrus_web_is_foldable_device = isFoldableDevice;
export const __tyrus_web_is_hdr_supported = isHdrSupported;
export const __tyrus_web_get_display_refresh_rate = getDisplayRefreshRate;
export const __tyrus_web_resize_image = resizeImage;
export const __tyrus_web_crop_image = cropImage;
export const __tyrus_web_get_visual_viewport_height = getVisualViewportHeight;
export const __tyrus_web_is_virtual_keyboard_open = isVirtualKeyboardOpen;
export const __tyrus_web_observe_element_size = observeElementSize;
export const __tyrus_web_observe_element_visibility = observeElementVisibility;
export const __tyrus_web_get_memory_usage_info = getMemoryUsageInfo;
export const __tyrus_web_show_modal_dialog = showModalDialog;
export const __tyrus_web_close_modal_dialog = closeModalDialog;
export const __tyrus_web_is_modal_dialog_open = isModalDialogOpen;
export const __tyrus_web_create_virtual_list = createVirtualList;
export const __tyrus_web_create_lazy_image = createLazyImage;
export const __tyrus_web_create_skeleton = createSkeleton;
export const __tyrus_web_run_worker_task = runWorkerTask;
export const __tyrus_web_create_worker_pool = createWorkerPool;
export const __tyrus_web_create_speech_recognizer = createSpeechRecognizer;
export const __tyrus_web_speak_text = speakText;
export const __tyrus_web_create_spatial_audio = createSpatialAudio;
export const __tyrus_web_create_barcode_scanner = createBarcodeScanner;
export const __tyrus_web_extract_dominant_color = extractDominantColor;
export const __tyrus_web_create_gamepad = createGamepad;
export const __tyrus_web_vibrate_device_pattern = vibrateDevicePattern;
export const __tyrus_web_create_wheel_zoom = createWheelZoom;
export const __tyrus_web_create_broadcast_channel = createBroadcastChannel;
export const __tyrus_web_create_shared_worker = createSharedWorker;
export const __tyrus_web_get_battery_status = getBatteryStatus;
export const __tyrus_web_get_effective_bandwidth = getEffectiveBandwidth;
export const __tyrus_web_get_round_trip_time = getRoundTripTime;
export const __tyrus_web_create_a11y_announcer = createA11yAnnouncer;
export const __tyrus_web_trap_focus_within = trapFocusWithin;
export const __tyrus_web_create_click_ripple = createClickRipple;
export const __tyrus_web_supports_css_selector = supportsCssSelector;
export const __tyrus_web_get_scrollbar_width = getScrollbarWidth;
export const __tyrus_web_scroll_into_view_smooth = scrollIntoViewSmooth;
export const __tyrus_web_create_scroll_spy = createScrollSpy;
export const __tyrus_web_create_virtual_scroll_window = createVirtualScrollWindow;
export const __tyrus_web_create_media_query_list = createMediaQueryList;
export const __tyrus_web_create_eye_dropper_picker = createEyeDropperPicker;
export const __tyrus_web_is_eye_dropper_available = isEyeDropperAvailable;
export const __tyrus_web_create_audio_visualizer = createAudioVisualizer;
export const __tyrus_web_capture_element_screenshot = captureElementScreenshot;
export const __tyrus_web_keep_screen_awake = keepScreenAwake;
export const __tyrus_web_is_screen_wake_lock_supported = isScreenWakeLockSupported;
export const __tyrus_web_send_beacon_data = sendBeaconData;
export const __tyrus_web_create_system_notification = createSystemNotification;
export const __tyrus_web_create_web_share_target = createWebShareTarget;
export const __tyrus_web_is_web_share_supported = isWebShareSupported;
export const __tyrus_web_set_document_css_variable = setDocumentCssVariable;
export const __tyrus_web_create_debounce_dispatcher = createDebounceDispatcher;
export const __tyrus_web_create_throttle_dispatcher = createThrottleDispatcher;
export const __tyrus_web_create_web_socket_client = createWebSocketClient;
export const __tyrus_web_is_touch_screen_device = isTouchScreenDevice;
export const __tyrus_web_create_indexed_db_client = createIndexedDbClient;
export const __tyrus_web_create_pointer_lock = createPointerLock;
export const __tyrus_web_is_pointer_lock_active = isPointerLockActive;
export const __tyrus_web_create_idle_callback = createIdleCallback;
export const __tyrus_web_create_network_bandwidth_sampler = createNetworkBandwidthSampler;
export const __tyrus_web_create_url_search_params = createUrlSearchParams;
export const __tyrus_web_create_scroll_to_offset = createScrollToOffset;
export const __tyrus_web_create_highlight_search = createHighlightSearch;
export const __tyrus_web_create_intersection_observer_ratio = createIntersectionObserverRatio;
export const __tyrus_web_create_clipboard_listener = createClipboardListener;
export const __tyrus_web_create_file_drop_reader = createFileDropReader;
export const __tyrus_web_create_before_unload_prompt = createBeforeUnloadPrompt;
export const __tyrus_web_is_online_connection = isOnlineConnection;
export const __tyrus_web_create_font_loader = createFontLoader;
export const __tyrus_web_is_font_available = isFontAvailable;
export const __tyrus_web_create_cookie_store = createCookieStore;
export const __tyrus_web_create_dom_mutation_watcher = createDomMutationWatcher;
export const __tyrus_web_get_device_cpu_cores = getDeviceCpuCores;
export const __tyrus_web_create_worker_task_queue = createWorkerTaskQueue;
export const __tyrus_web_create_page_visibility_tracker = createPageVisibilityTracker;
export const __tyrus_web_create_screen_orientation_lock = createScreenOrientationLock;
export const __tyrus_web_unlock_screen_orientation_lock = unlockScreenOrientationLock;
export const __tyrus_web_create_css_class_toggle = createCssClassToggle;
export const __tyrus_web_create_hover_card = createHoverCard;
export const __tyrus_web_create_long_press_listener = createLongPressListener;
export const __tyrus_web_create_click_away_listener = createClickAwayListener;
export const __tyrus_web_create_session_storage_store = createSessionStorageStore;
export const __tyrus_web_create_local_storage_store = createLocalStorageStore;
export const __tyrus_web_create_fps_meter = createFpsMeter;
export const __tyrus_web_create_focus_trap_container = createFocusTrapContainer;
export const __tyrus_web_create_smooth_scroll_top = createSmoothScrollTop;
export const __tyrus_web_create_smooth_scroll_bottom = createSmoothScrollBottom;
export const __tyrus_web_create_dynamic_favicon = createDynamicFavicon;
export const __tyrus_web_create_task = createTask;
