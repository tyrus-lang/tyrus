use super::source_map::{self, Mapping as WebSourceMapping};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tyrus_core::ast::*;
use tyrus_core::span::Span;

const WEB_RUNTIME_PREAMBLE: &str = r##"// --- Tyrus Web Reactive Runtime ---
let currentEffect = null;
let currentOwner = null;
let currentComponentState = null;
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
        return fn(() => disposeOwner(owner));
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
            return runWithOwner(record.owner, record.boundary, record.suspense, () => {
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

function patchKeyedDomNode(previous, nextNode, owner) {
    if (!previous || !nextNode || previous.nodeType !== nextNode.nodeType) return nextNode;
    if (previous.nodeType === 3) {
        if (previous.nodeValue !== nextNode.nodeValue) previous.nodeValue = nextNode.nodeValue;
        return previous;
    }
    if (previous.nodeType !== 1 || previous.tagName !== nextNode.tagName
        || __tyrus_dom_unpatchable.has(previous) || __tyrus_dom_unpatchable.has(nextNode)) return nextNode;

    transferOwnedDomHandlers(nextNode, previous, owner);
    previous.className = nextNode.className;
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
    if (typeof navigator !== "undefined" && navigator.clipboard) {
        await navigator.clipboard.writeText(String(text));
    }
}

export async function clipboardReadText() {
    if (typeof navigator !== "undefined" && navigator.clipboard) {
        return await navigator.clipboard.readText();
    }
    return "";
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
    if (typeof document !== "undefined" && document.documentElement && typeof document.documentElement.requestFullscreen === "function") {
        return document.documentElement.requestFullscreen();
    }
    return Promise.resolve();
}

export function exitFullscreen() {
    if (typeof document !== "undefined" && typeof document.exitFullscreen === "function" && document.fullscreenElement) {
        return document.exitFullscreen();
    }
    return Promise.resolve();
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
    if (typeof navigator !== "undefined" && typeof navigator.share === "function") {
        return navigator.share({
            title: title || undefined,
            text: text || undefined,
            url: url || undefined,
        });
    }
    return Promise.resolve();
}

export function canShare() {
    if (typeof navigator !== "undefined" && typeof navigator.canShare === "function") {
        return navigator.canShare({ text: "test" });
    }
    return false;
}

export function requestNotificationPermission() {
    if (typeof Notification !== "undefined" && typeof Notification.requestPermission === "function") {
        return Notification.requestPermission();
    }
    return Promise.resolve("denied");
}

export function showNotification(title, body) {
    if (typeof Notification !== "undefined" && Notification.permission === "granted") {
        new Notification(String(title), { body: body || undefined });
    }
}

export function setAppBadge(count) {
    if (typeof navigator !== "undefined" && typeof navigator.setAppBadge === "function") {
        return navigator.setAppBadge(count);
    }
    return Promise.resolve();
}

export function clearAppBadge() {
    if (typeof navigator !== "undefined" && typeof navigator.clearAppBadge === "function") {
        return navigator.clearAppBadge();
    }
    return Promise.resolve();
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
    if (typeof navigator !== "undefined" && navigator.geolocation) {
        return new Promise((resolve, reject) => {
            navigator.geolocation.getCurrentPosition(
                (pos) => resolve({
                    latitude: pos.coords.latitude,
                    longitude: pos.coords.longitude,
                    accuracy: pos.coords.accuracy,
                }),
                (err) => reject(new Error(err.message || "Geolocation error"))
            );
        });
    }
    return Promise.resolve({ latitude: 0, longitude: 0, accuracy: 0 });
}

export function getBattery() {
    if (typeof navigator !== "undefined" && typeof navigator.getBattery === "function") {
        return Promise.resolve().then(() => navigator.getBattery()).then((b) => ({
            level: b.level,
            charging: b.charging,
            chargingTime: b.chargingTime,
        })).catch(() => ({ level: 1.0, charging: true, chargingTime: 0 }));
    }
    return Promise.resolve({ level: 1.0, charging: true, chargingTime: 0 });
}

let __tyrus_wake_lock_sentinel = null;

export async function requestWakeLock() {
    if (typeof navigator !== "undefined" && "wakeLock" in navigator) {
        try {
            __tyrus_wake_lock_sentinel = await navigator.wakeLock.request("screen");
            return true;
        } catch (e) {
            return false;
        }
    }
    return false;
}

export async function releaseWakeLock() {
    if (__tyrus_wake_lock_sentinel) {
        try {
            await __tyrus_wake_lock_sentinel.release();
        } catch (e) {}
        __tyrus_wake_lock_sentinel = null;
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
    if (typeof navigator !== "undefined" && "serviceWorker" in navigator) {
        try {
            await navigator.serviceWorker.register(scriptUrl);
            return true;
        } catch (e) {
            return false;
        }
    }
    return false;
}

export async function unregisterServiceWorker() {
    if (typeof navigator !== "undefined" && "serviceWorker" in navigator) {
        try {
            const reg = await navigator.serviceWorker.getRegistration();
            if (reg) {
                return await reg.unregister();
            }
        } catch (e) {}
    }
    return false;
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
            return reject(new Error("IndexedDB not supported"));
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
            resolve(failed ? fallback : readResult());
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
    } catch (e) {
        return false;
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
    } catch (e) {
        return "";
    }
}

export async function idbDelete(key) {
    try {
        const db = await __open_tyrus_idb();
        const tx = db.transaction(__TYRUS_IDB_STORE, "readwrite");
        tx.objectStore(__TYRUS_IDB_STORE).delete(String(key));
        return __watch_tyrus_idb_transaction(db, tx, false, () => true);
    } catch (e) {
        return false;
    }
}

export async function idbClear() {
    try {
        const db = await __open_tyrus_idb();
        const tx = db.transaction(__TYRUS_IDB_STORE, "readwrite");
        tx.objectStore(__TYRUS_IDB_STORE).clear();
        return __watch_tyrus_idb_transaction(db, tx, false, () => true);
    } catch (e) {
        return false;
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
    if (typeof navigator !== "undefined" && navigator.mediaDevices && navigator.mediaDevices.getUserMedia) {
        try {
            const stream = await navigator.mediaDevices.getUserMedia({
                video: Boolean(video),
                audio: Boolean(audio),
            });
            if (stream && typeof stream.getTracks === "function") {
                for (const track of stream.getTracks()) {
                    try { track.stop(); } catch (e) {}
                }
            }
            return Boolean(stream);
        } catch (e) {
            return false;
        }
    }
    return false;
}

export async function getDisplayMedia() {
    if (typeof navigator !== "undefined" && navigator.mediaDevices && navigator.mediaDevices.getDisplayMedia) {
        try {
            const stream = await navigator.mediaDevices.getDisplayMedia();
            if (stream && typeof stream.getTracks === "function") {
                for (const track of stream.getTracks()) {
                    try { track.stop(); } catch (e) {}
                }
            }
            return Boolean(stream);
        } catch (e) {
            return false;
        }
    }
    return false;
}

export async function cachePut(cacheName, url, content) {
    if (typeof caches === "undefined") return false;
    try {
        const cache = await caches.open(cacheName);
        await cache.put(url, new Response(content, { headers: { "content-type": "text/plain" } }));
        return true;
    } catch (e) {
        return false;
    }
}

export async function cacheMatch(cacheName, url) {
    if (typeof caches === "undefined") return "";
    try {
        const cache = await caches.open(cacheName);
        const res = await cache.match(url);
        return res ? await res.text() : "";
    } catch (e) {
        return "";
    }
}

export async function cacheDelete(cacheName, url) {
    if (typeof caches === "undefined") return false;
    try {
        const cache = await caches.open(cacheName);
        return await cache.delete(url);
    } catch (e) {
        return false;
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
    if (typeof navigator !== "undefined" && navigator.permissions && navigator.permissions.query) {
        try {
            const p = await navigator.permissions.query({ name });
            return p.state;
        } catch (e) {
            return "denied";
        }
    }
    return "denied";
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
    if (typeof navigator !== "undefined" && navigator.storage && typeof navigator.storage.estimate === "function") {
        try {
            const est = await navigator.storage.estimate();
            return {
                quota: Number(est.quota || 0),
                usage: Number(est.usage || 0),
            };
        } catch (e) {
            return { quota: 0, usage: 0 };
        }
    }
    return { quota: 0, usage: 0 };
}

export async function isStoragePersisted() {
    if (typeof navigator !== "undefined" && navigator.storage && typeof navigator.storage.persisted === "function") {
        try {
            return await navigator.storage.persisted();
        } catch (e) {
            return false;
        }
    }
    return false;
}

export async function requestStoragePersistence() {
    if (typeof navigator !== "undefined" && navigator.storage && typeof navigator.storage.persist === "function") {
        try {
            return await navigator.storage.persist();
        } catch (e) {
            return false;
        }
    }
    return false;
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

export async function lockScreenOrientation(orientation) {
    if (typeof screen !== "undefined" && screen.orientation && typeof screen.orientation.lock === "function") {
        try {
            await screen.orientation.lock(orientation);
            return true;
        } catch (e) {
            return false;
        }
    }
    return false;
}

export function unlockScreenOrientation() {
    if (typeof screen !== "undefined" && screen.orientation && typeof screen.orientation.unlock === "function") {
        screen.orientation.unlock();
    }
}

export async function copyToClipboard(text) {
    if (typeof navigator !== "undefined" && navigator.clipboard && typeof navigator.clipboard.writeText === "function") {
        try {
            await navigator.clipboard.writeText(String(text));
            return true;
        } catch (e) {
            return false;
        }
    }
    return false;
}

export async function readFromClipboard() {
    if (typeof navigator !== "undefined" && navigator.clipboard && typeof navigator.clipboard.readText === "function") {
        try {
            return await navigator.clipboard.readText();
        } catch (e) {
            return "";
        }
    }
    return "";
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
    const patParts = String(pattern || "").split("/").filter(Boolean);
    const pathParts = String(path || "").split("/").filter(Boolean);
    if (patParts.length !== pathParts.length) return null;
    const params = {};
    for (let i = 0; i < patParts.length; i++) {
        if (patParts[i].startsWith(":")) {
            try {
                params[patParts[i].slice(1)] = decodeURIComponent(pathParts[i]);
            } catch (_) {
                return null;
            }
        } else if (patParts[i] !== pathParts[i]) {
            return null;
        }
    }
    return JSON.stringify(params);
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
    if (typeof crypto !== "undefined" && crypto.subtle && typeof crypto.subtle.digest === "function") {
        try {
            const enc = new TextEncoder();
            const buf = await crypto.subtle.digest(String(algorithm || "SHA-256"), enc.encode(String(data || "")));
            return Array.from(new Uint8Array(buf)).map((b) => b.toString(16).padStart(2, "0")).join("");
        } catch (e) {
            return "";
        }
    }
    return "";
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
    } catch (e) {
        return [];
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
    } catch (e) {
        return 0;
    }
}

export async function compressString(data, format) {
    if (typeof CompressionStream !== "undefined") {
        try {
            const enc = new TextEncoder();
            const cs = new CompressionStream((format && String(format)) || "gzip");
            const writer = cs.writable.getWriter();
            writer.write(enc.encode(String(data || "")));
            writer.close();
            const buf = await new Response(cs.readable).arrayBuffer();
            const bytes = new Uint8Array(buf);
            let binary = "";
            for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i]);
            return btoa(binary);
        } catch (e) {
            return "";
        }
    }
    return "";
}

export async function decompressString(base64Data, format) {
    if (typeof DecompressionStream !== "undefined" && base64Data) {
        try {
            const binary = atob(String(base64Data));
            const bytes = new Uint8Array(binary.length);
            for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
            const ds = new DecompressionStream((format && String(format)) || "gzip");
            const writer = ds.writable.getWriter();
            writer.write(bytes);
            writer.close();
            return await new Response(ds.readable).text();
        } catch (e) {
            return "";
        }
    }
    return "";
}

export async function requestPointerLock(selector) {
    if (typeof document !== "undefined" && selector) {
        const el = document.querySelector(selector);
        if (el && typeof el.requestPointerLock === "function") {
            try {
                const res = el.requestPointerLock();
                if (res instanceof Promise) await res;
                return true;
            } catch (e) {
                return false;
            }
        }
    }
    return false;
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
    if (typeof Audio !== "undefined" && url) {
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
        } catch (e) {
            if (audio) {
                const dispose = __tyrus_audio_element_disposers.get(audio);
                if (dispose) dispose();
            }
        }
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
    if (typeof DOMParser === "undefined" || typeof document === "undefined") return escapeHtml(source);
    const parsed = new DOMParser().parseFromString(source, "text/html");
    const output = document.createElement("div");
    __tyrus_copy_safe_html_children(parsed.body, output);
    return output.innerHTML;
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
    if (typeof document === "undefined" || !selector) return false;
    const el = document.querySelector(selector);
    if (!el || typeof navigator === "undefined" || !navigator.clipboard) return false;
    try {
        await navigator.clipboard.writeText(el.textContent || "");
        return true;
    } catch (e) {
        return false;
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
    if (typeof document === "undefined" || !canvasSelector) return async () => "";
    const canvas = document.querySelector(canvasSelector);
    if (!canvas || typeof canvas.captureStream !== "function" || typeof MediaRecorder === "undefined") {
        return async () => "";
    }
    const type = (mimeType && String(mimeType)) || "video/webm";
    let stream = null;
    let recorder = null;
    let chunks = [];

    return async (action) => {
        const act = String(action).toLowerCase();
        if (act === "start") {
            chunks = [];
            stream = canvas.captureStream(30);
            recorder = new MediaRecorder(stream, { mimeType: type });
            recorder.ondataavailable = (e) => {
                if (e.data && e.data.size > 0) chunks.push(e.data);
            };
            recorder.start();
            return "recording";
        } else if (act === "stop") {
            if (!recorder || recorder.state === "inactive") return "";
            return new Promise((resolve) => {
                recorder.onstop = () => {
                    const blob = new Blob(chunks, { type });
                    const url = URL.createObjectURL(blob);
                    if (stream && typeof stream.getTracks === "function") {
                        for (const track of stream.getTracks()) {
                            try { track.stop(); } catch {}
                        }
                    }
                    stream = null;
                    recorder = null;
                    resolve(url);
                };
                recorder.stop();
            });
        }
        return "";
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
    if (typeof window === "undefined" || !window.crypto || !window.crypto.subtle) return "";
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
        return Array.from(new Uint8Array(signature))
            .map(b => b.toString(16).padStart(2, "0"))
            .join("");
    } catch (e) {
        return "";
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
    if (typeof window === "undefined" || typeof RTCPeerConnection === "undefined") {
        return async () => "";
    }
    let config = { iceServers: [{ urls: "stun:stun.l.google.com:19302" }] };
    try {
        if (configJson) {
            config = typeof configJson === "string" ? JSON.parse(configJson) : configJson;
        }
    } catch (e) {}

    let pc = null;
    try {
        pc = new RTCPeerConnection(config);
        if (typeof onIceCandidate === "function") {
            pc.onicecandidate = (e) => {
                if (e.candidate) {
                    onIceCandidate(JSON.stringify(e.candidate));
                }
            };
        }
        if (typeof onTrack === "function") {
            pc.ontrack = (e) => {
                onTrack(e.track ? e.track.kind : "unknown");
            };
        }
    } catch (e) {}

    const controller = async (action, payload) => {
        if (!pc) return "";
        const act = String(action).toLowerCase();
        if (act === "createoffer") {
            const offer = await pc.createOffer();
            await pc.setLocalDescription(offer);
            return JSON.stringify(offer);
        } else if (act === "createanswer") {
            const answer = await pc.createAnswer();
            await pc.setLocalDescription(answer);
            return JSON.stringify(answer);
        } else if (act === "setremote") {
            try {
                const sdp = typeof payload === "string" ? JSON.parse(payload) : payload;
                await pc.setRemoteDescription(new RTCSessionDescription(sdp));
                return "ok";
            } catch (e) {
                return "error";
            }
        } else if (act === "addice") {
            try {
                const candidate = typeof payload === "string" ? JSON.parse(payload) : payload;
                await pc.addIceCandidate(new RTCIceCandidate(candidate));
                return "ok";
            } catch (e) {
                return "error";
            }
        } else if (act === "close") {
            pc.close();
            return "closed";
        }
        return "";
    };

    onCleanup(() => {
        if (pc) {
            try { pc.close(); } catch (e) {}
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
    if (typeof navigator === "undefined" || !navigator.clipboard || typeof ClipboardItem === "undefined") {
        return false;
    }
    try {
        const type = String(mimeType || "text/plain");
        const blob = new Blob([blobData], { type });
        await navigator.clipboard.write([
            new ClipboardItem({ [type]: blob })
        ]);
        return true;
    } catch (e) {
        return false;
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

export async function resizeImage(dataUrl, maxW, maxH, quality) {
    if (typeof document === "undefined" || typeof Image === "undefined") return dataUrl;
    const limitW = Number(maxW);
    const limitH = Number(maxH);
    if (!Number.isFinite(limitW) || !Number.isFinite(limitH) || limitW <= 0 || limitH <= 0) return dataUrl;
    return new Promise((resolve) => {
        let img;
        try { img = new Image(); } catch (_) { resolve(dataUrl); return; }
        img.onload = () => {
            try {
                let w = img.width;
                let h = img.height;
                if (!(w > 0 && h > 0)) { resolve(dataUrl); return; }
                if (w > limitW || h > limitH) {
                    const ratio = Math.min(limitW / w, limitH / h);
                    w = Math.max(1, Math.round(w * ratio));
                    h = Math.max(1, Math.round(h * ratio));
                }
                const canvas = document.createElement("canvas");
                canvas.width = w;
                canvas.height = h;
                const ctx = canvas.getContext("2d");
                if (!ctx) { resolve(dataUrl); return; }
                ctx.drawImage(img, 0, 0, w, h);
                const rawQuality = quality != null ? Number(quality) : 0.92;
                const q = Number.isFinite(rawQuality) ? Math.max(0, Math.min(1, rawQuality)) : 0.92;
                resolve(canvas.toDataURL("image/jpeg", q));
            } catch (_) {
                resolve(dataUrl);
            }
        };
        img.onerror = () => resolve(dataUrl);
        try { img.src = dataUrl; } catch (_) { resolve(dataUrl); }
    });
}

export async function cropImage(dataUrl, x, y, w, h) {
    if (typeof document === "undefined" || typeof Image === "undefined") return dataUrl;
    const sourceX = Number(x), sourceY = Number(y), width = Number(w), height = Number(h);
    if (![sourceX, sourceY, width, height].every(Number.isFinite) || width <= 0 || height <= 0) return dataUrl;
    return new Promise((resolve) => {
        let img;
        try { img = new Image(); } catch (_) { resolve(dataUrl); return; }
        img.onload = () => {
            try {
                const canvas = document.createElement("canvas");
                canvas.width = width;
                canvas.height = height;
                const ctx = canvas.getContext("2d");
                if (!ctx) { resolve(dataUrl); return; }
                ctx.drawImage(img, sourceX, sourceY, width, height, 0, 0, width, height);
                resolve(canvas.toDataURL("image/png"));
            } catch (_) {
                resolve(dataUrl);
            }
        };
        img.onerror = () => resolve(dataUrl);
        try { img.src = dataUrl; } catch (_) { resolve(dataUrl); }
    });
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
    if (typeof Worker === "undefined") return "";
    const owner = currentOwner;
    const boundary = currentErrorBoundary;
    const suspense = currentSuspense;
    return new Promise((resolve, reject) => {
        let worker;
        let settled = false;
        const dispose = registerOwnedCleanup(() => {
            if (settled) return;
            settled = true;
            try { worker?.terminate(); } catch {}
            reject(new Error("Worker task owner has been disposed"));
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
            worker.onmessage = (event) => finish(() => {
                resolve(typeof event.data === "string" ? event.data : JSON.stringify(event.data));
            });
            worker.onerror = (error) => finish(() => reject(error));
            worker.postMessage(payloadJson);
        } catch (error) {
            finish(() => reject(error));
        }
    });
}

export function createWorkerPool(workerScriptUrl, poolSize) {
    if (typeof Worker === "undefined") return async () => "";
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
                task.resolve(typeof e.data === "string" ? e.data : JSON.stringify(e.data));
                workers.push(w);
                dispatchNext();
            });
        };
        w.onerror = (err) => {
            if (disposed) return;
            runWithOwner(owner, boundary, suspense, () => {
                activeTasks.delete(task);
                task.reject(err);
                workers.push(w);
                dispatchNext();
            });
        };
        try {
            w.postMessage(task.payload);
        } catch (error) {
            activeTasks.delete(task);
            task.reject(error);
            workers.push(w);
            dispatchNext();
        }
    }

    registerOwnedCleanup(() => {
        disposed = true;
        const error = new Error("Worker pool owner has been disposed");
        for (const task of activeTasks) task.reject(error);
        for (const task of queue) task.reject(error);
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
        if (disposed || (owner && owner.disposed)) return Promise.reject(new Error("Worker pool has been disposed"));
        if (workers.length === 0 && activeTasks.size === 0) {
            return Promise.reject(new Error("Worker pool has no available workers"));
        }
        return new Promise((resolve, reject) => {
            const task = { payload, resolve, reject };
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
    if (typeof document === "undefined" || typeof Image === "undefined") return "#000000";
    return new Promise((resolve) => {
        let img;
        try { img = new Image(); } catch (_) { resolve("#000000"); return; }
        img.onload = () => {
            try {
                const canvas = document.createElement("canvas");
                canvas.width = 10;
                canvas.height = 10;
                const ctx = canvas.getContext("2d");
                if (!ctx) { resolve("#000000"); return; }
                ctx.drawImage(img, 0, 0, 10, 10);
                const data = ctx.getImageData(0, 0, 10, 10).data;
                if (!data.length) { resolve("#000000"); return; }
                let r = 0, g = 0, b = 0;
                for (let i = 0; i < data.length; i += 4) {
                    r += data[i];
                    g += data[i + 1];
                    b += data[i + 2];
                }
                const count = data.length / 4;
                const hex = "#" + [r / count, g / count, b / count]
                    .map(v => Math.round(v).toString(16).padStart(2, "0"))
                    .join("");
                resolve(hex);
            } catch (_) {
                resolve("#000000");
            }
        };
        img.onerror = () => resolve("#000000");
        try { img.src = dataUrl; } catch (_) { resolve("#000000"); }
    });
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
    if (typeof navigator === "undefined" || typeof navigator.getBattery !== "function") return "{}";
    try {
        const b = await navigator.getBattery();
        return JSON.stringify({
            charging: b.charging,
            level: b.level,
            chargingTime: b.chargingTime,
            dischargingTime: b.dischargingTime
        });
    } catch (e) {
        return "{}";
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
    if (typeof window === "undefined" || !window.EyeDropper) return "";
    try {
        const eyeDropper = new window.EyeDropper();
        const result = await eyeDropper.open();
        return result && result.sRGBHex ? String(result.sRGBHex) : "";
    } catch {
        return "";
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
    if (typeof document === "undefined" || !selector) return "";
    try {
        const el = document.querySelector(selector);
        if (!el || typeof Image === "undefined" || typeof XMLSerializer === "undefined") return "";
        const rect = el.getBoundingClientRect();
        const canvas = document.createElement("canvas");
        canvas.width = Math.max(1, Math.round(rect.width));
        canvas.height = Math.max(1, Math.round(rect.height));
        const ctx = canvas.getContext("2d");
        if (!ctx) return "";
        const clone = el.cloneNode(true);
        const xml = new XMLSerializer().serializeToString(clone);
        const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${canvas.width}" height="${canvas.height}"><foreignObject width="100%" height="100%">${xml}</foreignObject></svg>`;
        const img = new Image();
        return new Promise((resolve) => {
            img.onload = () => {
                try {
                    ctx.drawImage(img, 0, 0);
                    resolve(canvas.toDataURL("image/png"));
                } catch (_) {
                    resolve("");
                }
            };
            img.onerror = () => resolve("");
            try {
                img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg);
            } catch (_) {
                resolve("");
            }
        });
    } catch (_) {
        return "";
    }
}

let __tyrus_screen_wake_sentinel = null;
export async function keepScreenAwake(enable) {
    if (typeof navigator === "undefined" || !("wakeLock" in navigator)) return false;
    try {
        if (enable) {
            if (!__tyrus_screen_wake_sentinel) {
                __tyrus_screen_wake_sentinel = await navigator.wakeLock.request("screen");
            }
            return true;
        } else {
            if (__tyrus_screen_wake_sentinel) {
                await __tyrus_screen_wake_sentinel.release();
                __tyrus_screen_wake_sentinel = null;
            }
            return false;
        }
    } catch {
        return false;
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
    if (typeof window === "undefined" || !("Notification" in window) || !title) return false;
    try {
        let perm = Notification.permission;
        if (perm === "default") {
            perm = await Notification.requestPermission();
        }
        if (perm === "granted") {
            new Notification(String(title), {
                body: body ? String(body) : undefined,
                icon: iconUrl ? String(iconUrl) : undefined
            });
            return true;
        }
        return false;
    } catch {
        return false;
    }
}

export async function createWebShareTarget(title, text, url) {
    if (typeof navigator === "undefined" || !navigator.share) return false;
    try {
        await navigator.share({
            title: title ? String(title) : undefined,
            text: text ? String(text) : undefined,
            url: url ? String(url) : undefined
        });
        return true;
    } catch {
        return false;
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
    if (typeof indexedDB === "undefined" || !dbName || !storeName) {
        return async () => "";
    }
    const openDb = () => new Promise((resolve, reject) => {
        const req = indexedDB.open(String(dbName), 1);
        req.onupgradeneeded = () => {
            const db = req.result;
            if (!db.objectStoreNames.contains(storeName)) {
                db.createObjectStore(storeName);
            }
        };
        req.onsuccess = () => resolve(req.result);
        req.onerror = () => reject(req.error);
    });

    return async (action, key, value) => {
        if (!["get", "set", "delete", "clear"].includes(action)) return "";
        let db;
        try {
            db = await openDb();
            const tx = db.transaction(storeName, action === "get" ? "readonly" : "readwrite");
            const store = tx.objectStore(storeName);
            return new Promise((resolve) => {
                let result = "";
                let settled = false;
                const finish = (value) => {
                    if (settled) return;
                    settled = true;
                    try { db.close(); } catch (_) {}
                    resolve(value);
                };
                tx.oncomplete = () => finish(result);
                tx.onerror = () => finish("");
                tx.onabort = () => finish("");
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
                    req.onerror = () => { result = ""; };
                } catch (_) {
                    finish("");
                }
            });
        } catch {
            try { db?.close(); } catch (_) {}
            return "";
        }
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
    if (typeof document === "undefined" || !document.fonts || !fontFamily || !fontUrl) return false;
    try {
        const font = new FontFace(String(fontFamily), `url(${fontUrl})`);
        const loaded = await font.load();
        document.fonts.add(loaded);
        return true;
    } catch {
        return false;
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
            item.reject(error);
            processQueue();
        }));
    };
    registerOwnedCleanup(() => {
        disposed = true;
        const error = new Error("Worker task queue owner has been disposed");
        for (const item of activeTasks) item.reject(error);
        for (const item of queue) item.reject(error);
        activeTasks.clear();
        queue.length = 0;
    }, owner);
    return (taskPayload) => {
        if (disposed || (owner && owner.disposed)) return Promise.reject(new Error("Worker task queue has been disposed"));
        return new Promise((resolve, reject) => {
            queue.push({ payload: String(taskPayload ?? ""), resolve, reject });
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
    if (typeof screen === "undefined" || !screen.orientation || typeof screen.orientation.lock !== "function") return false;
    try {
        await screen.orientation.lock(String(orientation || "portrait"));
        return true;
    } catch {
        return false;
    }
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
        setLoading(true);
        setError(null);
        setStatus("pending");

        let result;
        try {
            result = typeof fetcher === "function" ? fetcher(controller ? controller.signal : undefined) : fetcher;
        } catch (err) {
            if (active && requestGeneration === generation) {
                activeController = null;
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
                setData(result);
                setLoading(false);
                setStatus("success");
            }
            return Promise.resolve(result);
        }

        const request = Promise.resolve(result).then((value) => {
            if (active && requestGeneration === generation) {
                activeController = null;
                setData(value);
                setLoading(false);
                setStatus("success");
            }
            return value;
        }, (err) => {
            if (active && requestGeneration === generation) {
                activeController = null;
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

    return [reader, refetch];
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

export function startTransition(fn) {
    setIsGlobalPending(true);
    currentTransitionCount++;
    const finish = () => {
        currentTransitionCount = Math.max(0, currentTransitionCount - 1);
        if (currentTransitionCount === 0) {
            setIsGlobalPending(false);
        }
    };
    try {
        const res = fn();
        return Promise.resolve(res).then(
            () => {
                finish();
            },
            (error) => {
                finish();
                throw error;
            }
        );
    } catch (err) {
        finish();
        return Promise.reject(err);
    }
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
        try {
            const res = task();
            return Promise.resolve(res).then(
                () => {
                    finish();
                },
                (error) => {
                    finish();
                    throw error;
                }
            );
        } catch (err) {
            finish();
            return Promise.reject(err);
        }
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
        const renderItem = typeof vnode.children[0] === "function" ? vnode.children[0] : null;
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
        const renderItem = typeof vnode.children?.[0] === "function" ? vnode.children[0] : null;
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
        const compProp = vnode.props ? vnode.props.component : null;
        const comp = typeof compProp === "function" && compProp.length === 0 && !compProp.prototype ? compProp() : compProp;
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
        const nextVNode = vnode.tag(vnode.props, vnode.children);
        return renderToString(nextVNode);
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
            serialized = JSON.stringify(body);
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

export function render(vnode) {
    if (vnode === null || vnode === undefined || vnode === false) {
        return document.createTextNode("");
    }
    if (Array.isArray(vnode)) {
        const frag = document.createDocumentFragment();
        for (const item of vnode) {
            frag.appendChild(render(item));
        }
        return frag;
    }
    if (typeof vnode === "function") {
        const container = document.createElement("span");
        container.className = "tyrus-reactive-slot";
        container.style.display = "contents";
        __tyrus_dom_unpatchable.add(container);
        effect(() => {
            const previousBoundary = currentErrorBoundary;
            if (typeof vnode.__tyrusErrorBoundary === "function") {
                currentErrorBoundary = vnode.__tyrusErrorBoundary;
            }
            try {
                const next = vnode();
                if (next && next.__isVNode) {
                    const nextDom = render(next);
                    container.replaceChildren(nextDom);
                } else if (Array.isArray(next)) {
                    const listContainer = document.createElement("span");
                    listContainer.className = "tyrus-list-slot";
                    listContainer.style.display = "contents";
                    for (const item of next) {
                        listContainer.appendChild(render(item));
                    }
                    container.replaceChildren(listContainer);
                } else {
                    const textVal = String(next ?? "");
                    const textNode = document.createTextNode(textVal);
                    container.replaceChildren(textNode);
                }
            } finally {
                currentErrorBoundary = previousBoundary;
            }
        });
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
        });
    }
    if (vnode.tag === For || vnode.__isFor) {
        const listProps = vnode.props || {};
        const fallbackProp = listProps.fallback;
        const keyBy = listProps.keyBy;
        const renderItem = typeof vnode.children[0] === "function" ? vnode.children[0] : null;
        const listOwner = createOwner(currentOwner);
        const wrapper = document.createElement("span");
        wrapper.className = "tyrus-list-slot";
        wrapper.style.display = "contents";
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
                                currentComponentState = previousComponentState;
                                currentEffect = null;
                                const nextDom = render(componentVNode);
                                patchKeyedComponentDom(record.slot, nextDom, outputOwner);
                                renderedItem = record.slot.firstChild;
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
                    renderedItem = render(itemVNode);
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
                        wrapper.replaceChildren(render(fallback));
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
                    const slot = document.createElement("span");
                    slot.style.display = "contents";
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
        const renderItem = typeof vnode.children?.[0] === "function" ? vnode.children[0] : null;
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
        });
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
                        return document.createTextNode(String(err));
                    }
                }
                return fallbackProp !== undefined ? fallbackProp : document.createTextNode(String(err));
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
        return render(boundaryRender);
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

        const wrapper = document.createElement("span");
        wrapper.className = "tyrus-suspense-slot";
        wrapper.style.display = "contents";
        const contentContainer = document.createElement("span");
        contentContainer.className = "tyrus-suspense-content";
        contentContainer.style.display = "contents";
        const prevSuspense = currentSuspense;
        currentSuspense = suspenseCtx;
        let disposeContent = () => {};
        try {
            const rawChildren = childrenList.length === 1 ? childrenList[0] : childrenList;
            createRoot((dispose) => {
                disposeContent = dispose;
                contentContainer.appendChild(render(rawChildren));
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
                fallbackContainer = document.createElement("span");
                fallbackContainer.className = "tyrus-suspense-fallback";
                fallbackContainer.style.display = "contents";
                const fallbackNode = typeof fallbackProp === "function" ? fallbackProp() : fallbackProp;
                if (fallbackNode !== undefined && fallbackNode !== null) {
                    createRoot((dispose) => {
                        disposeFallback = dispose;
                        fallbackContainer.appendChild(render(fallbackNode));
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
        const compProp = vnode.props ? vnode.props.component : null;
        const restProps = Object.assign({}, vnode.props);
        delete restProps.component;
        const childrenList = vnode.children || [];
        return render(() => {
            const comp = typeof compProp === "function" && compProp.length === 0 && !compProp.prototype ? compProp() : compProp;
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
        });
    }
    if (typeof vnode.tag === "function") {
        const componentOwner = createOwner(currentOwner);
        const prevOwner = currentOwner;
        const prev = currentEffect;
        currentOwner = componentOwner;
        currentEffect = null;
        try {
            const nextVNode = vnode.tag(vnode.props, vnode.children);
            return render(nextVNode);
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
        }
    }
    const dom = document.createElement(vnode.tag || "div");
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
                    dom.className = val ?? "";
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
            dom.className = value;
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
    for (const child of vnode.children) {
        dom.appendChild(render(child));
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
function __tyrus_get_current_path() {
    if (typeof window === "undefined") return "/";
    const hash = window.location.hash;
    if (hash && hash.startsWith("#/")) {
        return __tyrus_normalize_route_path(hash.slice(1));
    }
    let p = window.location.pathname || "/";
    if (p.endsWith("/index.html")) {
        p = p.slice(0, -"/index.html".length) || "/";
    }
    return __tyrus_normalize_route_path(p);
}

const [__tyrus_router_path, __tyrus_router_set_path] = signal(__tyrus_get_current_path());
const [__tyrus_router_params, __tyrus_router_set_params] = signal({});
const [__tyrus_router_outlet, __tyrus_router_set_outlet] = signal(null);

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
        }
    });
}

export function navigate(to) {
    if (typeof window === "undefined") return;
    const isHashMode = window.location.hash.startsWith("#/") || window.location.protocol === "file:";
    if (isHashMode) {
        window.location.hash = "#" + to;
    } else {
        if (window.location.pathname !== to) {
            window.history.pushState({}, "", to);
        }
    }
    __tyrus_router_set_path(__tyrus_normalize_route_path(to));
}

export function params() {
    return __tyrus_router_params;
}

export function location() {
    return {
        pathname: __tyrus_router_path,
        search: () => (typeof window !== "undefined" ? window.location.search : ""),
        hash: () => (typeof window !== "undefined" ? window.location.hash : ""),
    };
}

export const useParams = params;
export const useLocation = location;

function __tyrus_match_path(pattern, pathname) {
    if (pattern === "*") return {};
    const normPattern = __tyrus_normalize_route_path(pattern);
    const normPath = __tyrus_normalize_route_path(pathname);
    if (normPattern === normPath) return {};

    const pSegs = normPattern.split("/").filter(Boolean);
    const aSegs = normPath.split("/").filter(Boolean);

    if (pSegs.length !== aSegs.length) {
        if (pSegs.length > 0 && pSegs[pSegs.length - 1] === "*") {
            if (aSegs.length >= pSegs.length - 1) {
                return {};
            }
        }
        return null;
    }

    const params = {};
    for (let i = 0; i < pSegs.length; i++) {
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
        let matchedRoute = null;
        let matchedParams = {};
        let matchedChild = null;
        let wildcardRoute = null;

        for (const r of routes) {
            if (r.path === "*") {
                wildcardRoute = r;
                continue;
            }
            if (r.childRoutes && r.childRoutes.length > 0) {
                for (const cr of r.childRoutes) {
                    const cparams = __tyrus_match_path(cr.path, current);
                    if (cparams !== null) {
                        matchedRoute = r;
                        matchedParams = cparams;
                        matchedChild = typeof cr.component === "function" ? h(cr.component, { params: cparams }) : (cr.component || null);
                        break;
                    }
                }
                if (matchedRoute) break;
            }
            const params = __tyrus_match_path(r.path, current);
            if (params !== null) {
                matchedRoute = r;
                matchedParams = params;
                break;
            }
        }

        const active = matchedRoute || wildcardRoute;
        if (!active) {
            __tyrus_router_set_outlet(null);
            return h("div", { class: "tyrus-route-404" }, "Page Not Found");
        }

        __tyrus_router_set_params(matchedParams);
        __tyrus_router_set_outlet(matchedChild);

        if (typeof active.component === "function") {
            return h(active.component, { params: matchedParams });
        } else if (active.component && active.component.__isVNode) {
            return active.component;
        }
        if (active.rawChildren && active.rawChildren.length > 0) {
            return h("div", { class: "tyrus-route-outlet" }, ...active.rawChildren);
        }
        return h("div", null);
    };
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
    return isHashMode ? `#${destination}` : String(to);
}

const __tyrus_route_prefetchers = [];
function __tyrus_prefetch_route(to) {
    const destination = __tyrus_link_destination(to);
    if (!destination) return;
    const path = __tyrus_normalize_route_path(destination);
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
        const nested = __tyrus_router_outlet();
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
    const defaultImports = {
        env: {
            tyrus_panic: (msg, line, col) => {
                console.error("Tyrus WebAssembly panic at line", line, "col", col);
                throw new Error("Tyrus WebAssembly panic");
            },
            ...(customImports.env || {}),
        },
        ...customImports,
    };
    let resolvedUrl = url;
    if (typeof resolvedUrl === "string" && !resolvedUrl.startsWith("http://") && !resolvedUrl.startsWith("https://") && !resolvedUrl.startsWith("/")) {
        if (resolvedUrl.startsWith("./")) {
            resolvedUrl = "/" + resolvedUrl.slice(2);
        } else if (!resolvedUrl.startsWith("../")) {
            resolvedUrl = "/public/wasm/" + (resolvedUrl.endsWith(".wasm") ? resolvedUrl : resolvedUrl + ".wasm");
        }
    }
    const response = await fetch(resolvedUrl);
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
    return clean;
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
export const __tyrus_web_raw_html = rawHtml;
export const __tyrus_web_sanitize_html = sanitizeHtml;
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
"##;

fn web_runtime_preamble_with_devtools() -> String {
    let mut source = WEB_RUNTIME_PREAMBLE.replace(
        "const __tyrus_signal_registry = new Set();",
        r#"const __tyrus_signal_registry = new Set();
const __tyrus_debug_data = { nextId: 0, signals: new Map(), effects: new Map(), owners: new Map(), resources: new Map(), timeline: [] };
let __tyrus_debug_signal_kind = "signal";
let __tyrus_debug_current_computed = null;
function __tyrus_debug_location() {
    const stack = new Error().stack;
    if (typeof stack !== "string") return null;
    const frame = stack.split("\n").slice(3).find(line => /:\d+:\d+\)?$/.test(line.trim()));
    if (!frame) return null;
    const match = frame.trim().match(/(?:\(|@)?([^()@]+):(\d+):(\d+)\)?$/);
    if (!match) return null;
    let file = match[1].trim().replace(/^at\s+/, "").replace(/^async\s+/, "");
    try {
        const url = new URL(file, typeof window === "undefined" ? "http://localhost/" : window.location.href);
        file = url.pathname;
    } catch {}
    return { file, line: Number(match[2]), column: Number(match[3]) };
}
function __tyrus_debug_value(value) {
    if (typeof value === "string") return `[string: ${value.length} characters]`;
    if (typeof value === "number" || typeof value === "boolean" || value === null) return value;
    if (Array.isArray(value)) return `[array: ${value.length} items]`;
    if (typeof value === "function") return "[function]";
    if (typeof value === "object") return "[object]";
    return `[${typeof value}]`;
}
function __tyrus_debug_event(type, details = {}) {
    __tyrus_debug_data.timeline.push({ id: ++__tyrus_debug_data.nextId, type, time: Date.now(), route: typeof window === "undefined" ? "" : window.location.pathname, ...details });
    if (__tyrus_debug_data.timeline.length > 500) __tyrus_debug_data.timeline.shift();
}
function __tyrus_debug_resolve_location(location) {
    if (!location || !location.file) return location;
    const file = location.file.replace(/^\/+/, "");
    const fileParts = file.split("/");
    const relativeFile = fileParts.slice(-2).join("/");
    const maps = typeof window === "undefined" ? null : window.__TYRUS_WEB_SOURCE_MAPS__;
    const mappings = maps && (maps[file] || maps[relativeFile] || maps[fileParts.pop()]);
    if (!Array.isArray(mappings)) return location;
    const line = location.line - 1;
    const column = location.column - 1;
    let selected = null;
    for (const mapping of mappings) {
        if (mapping.generatedLine > line || (mapping.generatedLine === line && mapping.generatedColumn > column)) break;
        selected = mapping;
    }
    if (!selected) return location;
    return { file: selected.source, line: selected.sourceLine + 1, column: selected.sourceColumn + 1, generated: location };
}
function __tyrus_debug_snapshot() {
    const recentUpdates = __tyrus_debug_data.timeline.filter(event => event.type === "signal-update" && Date.now() - event.time < 100).length;
    const warnings = [];
    if (recentUpdates > 80) warnings.push("Possible reactive update loop: more than 80 signal updates in 100 ms.");
    for (const effect of __tyrus_debug_data.effects.values()) if (!__tyrus_debug_data.owners.has(effect.owner)) warnings.push(`Effect #${effect.id} has no active owner.`);
    return {
        route: typeof window === "undefined" ? "" : window.location.pathname,
        signals: Array.from(__tyrus_debug_data.signals.values(), signal => ({ ...signal, location: __tyrus_debug_resolve_location(signal.location) })),
        effects: Array.from(__tyrus_debug_data.effects.values()).filter(effect => effect.active).map(effect => ({ ...effect, location: __tyrus_debug_resolve_location(effect.location) })),
        owners: Array.from(__tyrus_debug_data.owners.values()).filter(owner => !owner.disposed),
        resources: Array.from(__tyrus_debug_data.resources.values()),
        warnings,
        timeline: __tyrus_debug_data.timeline.map(event => event.location ? { ...event, location: __tyrus_debug_resolve_location(event.location) } : event)
    };
}
if (typeof window !== "undefined") window.__TYRUS_WEB_DEVTOOLS__ = { snapshot: __tyrus_debug_snapshot };"#,
    );
    source = source.replace(
        "const owner = { parent, children: new Set(), cleanups: [], disposed: false };",
        r#"const owner = { parent, children: new Set(), cleanups: [], disposed: false };
    owner.debugId = ++__tyrus_debug_data.nextId;
    __tyrus_debug_data.owners.set(owner.debugId, { id: owner.debugId, disposed: false, parent: parent?.debugId || null, route: typeof window === "undefined" ? "" : window.location.pathname });
    __tyrus_debug_event("owner-create", { owner: owner.debugId });"#,
    );
    source = source.replace(
        "owner.disposed = true;",
        "owner.disposed = true;\n    const debugOwner = __tyrus_debug_data.owners.get(owner.debugId);\n    if (debugOwner) debugOwner.disposed = true;\n    __tyrus_debug_event(\"owner-dispose\", { owner: owner.debugId });\n    __tyrus_debug_data.owners.delete(owner.debugId);",
    );
    source = source.replace(
        "const subscribers = new Set();\n    const read = () => {",
        r#"const subscribers = new Set();
    const debugId = ++__tyrus_debug_data.nextId;
    const debugRecord = { id: debugId, kind: __tyrus_debug_signal_kind, value: __tyrus_debug_value(initial), dependencies: [], owner: currentOwner?.debugId || null, route: typeof window === "undefined" ? "" : window.location.pathname, location: __tyrus_debug_location() };
    __tyrus_debug_data.signals.set(debugId, debugRecord);
    __tyrus_debug_event("signal-create", { signal: debugId, kind: debugRecord.kind });
    const read = () => {"#,
    );
    source = source.replace(
        "currentEffect.dependencies.add(subscribers);",
        "currentEffect.dependencies.add(subscribers);\n            if (currentEffect.debugDependencies) currentEffect.debugDependencies.add(debugId);",
    );
    source = source.replace(
        "const writeValue = (nextVal) => {",
        "read.__tyrusDebugId = debugId;\n    const writeValue = (nextVal) => {\n        if (nextVal === value && debugRecord.kind === \"computed\") __tyrus_debug_event(\"computed-unchanged\", { signal: debugId });",
    );
    source = source.replace(
        "value = nextVal;",
        "const previousValue = value;\n            value = nextVal;\n            debugRecord.value = __tyrus_debug_value(nextVal);\n            __tyrus_debug_event(\"signal-update\", { signal: debugId, previous: __tyrus_debug_value(previousValue), value: debugRecord.value });",
    );
    source = source.replace(
        "export function computed(fn) {\n    const [val, setVal] = signal(undefined);\n    effect(() => {\n        setVal(fn());\n    });\n    return val;\n}",
        "export function computed(fn) {\n    const previousKind = __tyrus_debug_signal_kind;\n    const previousComputed = __tyrus_debug_current_computed;\n    __tyrus_debug_signal_kind = \"computed\";\n    const [val, setVal] = signal(undefined);\n    __tyrus_debug_signal_kind = previousKind;\n    __tyrus_debug_current_computed = val.__tyrusDebugId;\n    effect(() => { setVal(fn()); });\n    __tyrus_debug_current_computed = previousComputed;\n    return val;\n}",
    );
    source = source.replace(
        "const computation = { dependencies: new Set(), owner: null, run: null, disposed: false };",
        r#"const computation = { dependencies: new Set(), owner: null, run: null, disposed: false, debugId: ++__tyrus_debug_data.nextId, debugDependencies: new Set() };
    __tyrus_debug_data.effects.set(computation.debugId, { id: computation.debugId, active: true, runs: 0, durationMs: 0, dependencies: [], owner: lifetime.debugId, computedSignal: __tyrus_debug_current_computed, route: typeof window === "undefined" ? "" : window.location.pathname, location: __tyrus_debug_location() });
    __tyrus_debug_event("effect-create", { effect: computation.debugId });"#,
    );
    source = source.replace(
        "computation.disposed = true;",
        "computation.disposed = true;\n        __tyrus_debug_data.effects.delete(computation.debugId);\n        __tyrus_debug_event(\"effect-dispose\", { effect: computation.debugId });",
    );
    source = source.replace(
        "currentEffect = computation;\n        currentOwner = computation.owner;\n        try {",
        "currentEffect = computation;\n        currentOwner = computation.owner;\n        computation.debugDependencies.clear();\n        const debugStarted = Date.now();\n        try {",
    );
    source = source.replace(
        "currentOwner.cleanups.push(() => __tyrus_signal_registry.delete(read));",
        "currentOwner.cleanups.push(() => { __tyrus_signal_registry.delete(read); __tyrus_debug_data.signals.delete(debugId); __tyrus_debug_event(\"signal-dispose\", { signal: debugId }); });",
    );
    if let (Some(start), Some(end)) = (
        source.find("export function resource(fetcher, initial) {"),
        source.find("const __tyrusWebOk ="),
    ) {
        let mut resource_source = source[start..end].to_string();
        resource_source = resource_source.replace(
            "let active = true;",
            "let active = true;\n    const debugResourceId = ++__tyrus_debug_data.nextId;\n    const debugResource = { id: debugResourceId, status: \"pending\", value: __tyrus_debug_value(initial), owner: owner?.debugId || null };\n    __tyrus_debug_data.resources.set(debugResourceId, debugResource);\n    __tyrus_debug_event(\"resource-create\", { resource: debugResourceId });",
        );
        resource_source = resource_source.replace(
            "active = false;",
            "active = false;\n            __tyrus_debug_data.resources.delete(debugResourceId);\n            __tyrus_debug_event(\"resource-dispose\", { resource: debugResourceId });",
        );
        for status in ["pending", "success", "error"] {
            resource_source = resource_source.replace(
                &format!("setStatus(\"{status}\");"),
                &format!("setStatus(\"{status}\"); debugResource.status = \"{status}\"; __tyrus_debug_event(\"resource-status\", {{ resource: debugResourceId, status: debugResource.status }});"),
            );
        }
        resource_source = resource_source.replace(
            "setData(value);",
            "setData(value); debugResource.value = __tyrus_debug_value(value);",
        );
        source.replace_range(start..end, &resource_source);
    }
    source = source.replace(
        "const componentOwner = createOwner(currentOwner);",
        "const componentOwner = createOwner(currentOwner);\n        const debugComponent = __tyrus_debug_data.owners.get(componentOwner.debugId);\n        if (debugComponent) debugComponent.label = vnode.tag.name || \"anonymous component\";",
    );
    source = source.replace(
        "currentEffect = prevEffect;\n            currentOwner = prevOwner;",
        r#"const debugEffect = __tyrus_debug_data.effects.get(computation.debugId);
            if (debugEffect) {
                const nextDependencies = Array.from(computation.debugDependencies);
                if (debugEffect.runs > 0 && (debugEffect.dependencies.length !== nextDependencies.length || debugEffect.dependencies.some(id => !nextDependencies.includes(id)))) {
                    __tyrus_debug_event("dynamic-dependencies", { effect: computation.debugId, previous: debugEffect.dependencies, current: nextDependencies });
                }
                debugEffect.runs += 1;
                debugEffect.durationMs = Date.now() - debugStarted;
                debugEffect.dependencies = nextDependencies;
            }
            __tyrus_debug_event("effect-run", { effect: computation.debugId, durationMs: Date.now() - debugStarted, dependencies: Array.from(computation.debugDependencies), location: debugEffect?.location || null });
            currentEffect = prevEffect;
            currentOwner = prevOwner;"#,
    );
    source
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebChunk {
    pub file_name: String,
    pub css_file_name: Option<String>,
    pub css_source: Option<String>,
    pub module_path: String,
    pub export_name: String,
    pub symbol: String,
    pub source: String,
    pub source_map: Option<String>,
}

#[derive(Debug, Clone)]
pub struct WebBundle {
    pub app_js: String,
    pub css: String,
    pub chunks: Vec<WebChunk>,
    pub source_map: Option<String>,
}

fn attach_source_map(
    output: &mut String,
    file_key: &str,
    map_url: &str,
    source_map_json: &str,
) -> Result<(), String> {
    let source_map: serde_json::Value = serde_json::from_str(source_map_json)
        .map_err(|error| format!("internal: generated source map is invalid: {error}"))?;
    let mappings =
        serde_json::to_string(source_map.get("x_tyrusMappings").ok_or_else(|| {
            "internal: generated source map has no Tyrus mapping table".to_string()
        })?)
        .map_err(|error| format!("internal: could not encode source map table: {error}"))?;
    let file_key = serde_json::to_string(file_key)
        .map_err(|error| format!("internal: could not encode source map filename: {error}"))?;
    output.push_str(&format!(
        "\nif (typeof window !== \"undefined\") {{ window.__TYRUS_WEB_SOURCE_MAPS__ ||= Object.create(null); window.__TYRUS_WEB_SOURCE_MAPS__[{file_key}] = {mappings}; }}\n//# sourceMappingURL={map_url}\n"
    ));
    Ok(())
}

#[cfg(test)]
pub fn emit_web_bundle(
    program: &Program,
    project_dir: &Path,
    public_env: &[(String, Expr)],
) -> Result<(String, String), String> {
    let bundle = emit_web_bundle_with_chunks(program, project_dir, public_env)?;
    Ok((bundle.app_js, bundle.css))
}

#[cfg(test)]
pub fn emit_web_bundle_with_chunks(
    program: &Program,
    project_dir: &Path,
    public_env: &[(String, Expr)],
) -> Result<WebBundle, String> {
    emit_web_bundle_with_devtools(program, project_dir, public_env, false)
}

pub fn emit_web_bundle_with_devtools(
    program: &Program,
    project_dir: &Path,
    public_env: &[(String, Expr)],
    devtools: bool,
) -> Result<WebBundle, String> {
    let src_dir = project_dir.join("src");
    let component_styles = discover_component_styles(&src_dir);
    let all_scoped_css = component_styles
        .values()
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");

    let global_css = std::fs::read_to_string(project_dir.join("style.css"))
        .or_else(|_| std::fs::read_to_string(src_dir.join("style.css")))
        .unwrap_or_default();

    let combined_css = combine_web_css(&global_css, &all_scoped_css);

    let public_env = public_env
        .iter()
        .map(|(name, value)| {
            emit_env_literal(value)
                .map(|literal| (name.clone(), literal))
                .ok_or_else(|| {
                    format!("internal: public environment variable `{name}` is not a literal")
                })
        })
        .collect::<Result<HashMap<_, _>, _>>()?;
    let mut emitter = WebEmitter::new(
        component_styles.clone(),
        all_scoped_css.clone(),
        public_env.clone(),
        project_dir,
    );
    emitter.emit_program(program);
    if emitter.output.contains("__TYRUS_PRIVATE_ENV_ACCESS__") {
        return Err("browser code cannot access private `process.env` variables; expose only variables prefixed with `TYRUS_PUBLIC_`".to_string());
    }

    let mut chunk_modules = Vec::<(usize, String, String, String)>::new();
    for module in &program.module_graph {
        for exported in &module.exports {
            if exported.name == tyrus_core::ast::DEFAULT_EXPORT || exported.target.is_empty() {
                continue;
            }
            let route_getter = format!("get component() {{ return {}; }}", exported.target);
            if emitter.output.contains(&route_getter) {
                chunk_modules.push((
                    module.item_range.start,
                    module.path.clone(),
                    exported.name.clone(),
                    exported.target.clone(),
                ));
                break;
            }
        }
    }
    chunk_modules.sort_by(|left, right| left.1.cmp(&right.1));
    chunk_modules.dedup_by(|left, right| left.1 == right.1);

    if chunk_modules.is_empty() {
        if devtools {
            let mut dev_emitter =
                WebEmitter::new(component_styles, all_scoped_css, public_env, project_dir);
            dev_emitter.devtools = true;
            dev_emitter.source_maps = true;
            dev_emitter.emit_program(program);
            let source_map = source_map::build("app.js", project_dir, &dev_emitter.source_mappings);
            let mut app_js = dev_emitter.output;
            if let Some(source_map) = &source_map {
                attach_source_map(&mut app_js, "app.js", "app.js.map", source_map)?;
            }
            return Ok(WebBundle {
                app_js,
                css: combined_css,
                chunks: Vec::new(),
                source_map,
            });
        }
        return Ok(WebBundle {
            app_js: emitter.output,
            css: combined_css,
            chunks: Vec::new(),
            source_map: None,
        });
    }

    let route_style_keys = chunk_modules
        .iter()
        .map(|(_, _, export, _)| export.as_str())
        .filter(|name| component_styles.contains_key(*name))
        .collect::<HashSet<_>>();
    let app_scoped_css = component_styles
        .iter()
        .filter(|(name, _)| !route_style_keys.contains(name.as_str()))
        .map(|(_, css)| css.clone())
        .collect::<Vec<_>>()
        .join("\n");
    let app_css = combine_web_css(&global_css, &app_scoped_css);

    let moved_ranges = chunk_modules
        .iter()
        .filter_map(|(start, path, _, _)| {
            program
                .module_graph
                .iter()
                .find(|module| module.path == *path)
                .map(|module| (*start, module.item_range.clone()))
        })
        .collect::<Vec<_>>();
    let mut app_program = program.clone();
    let retained_indices: Vec<usize> = program
        .items
        .iter()
        .enumerate()
        .filter(|(index, _)| !moved_ranges.iter().any(|(_, range)| range.contains(index)))
        .map(|(index, _)| index)
        .collect();
    app_program.items = retained_indices
        .iter()
        .filter_map(|index| program.items.get(*index).cloned())
        .collect();
    for module in &mut app_program.module_graph {
        let start = retained_indices
            .iter()
            .take_while(|index| **index < module.item_range.start)
            .count();
        let end = retained_indices
            .iter()
            .take_while(|index| **index < module.item_range.end)
            .count();
        module.item_range = start..end;
    }
    let mut app_emitter = WebEmitter::new(
        component_styles.clone(),
        app_scoped_css,
        public_env.clone(),
        project_dir,
    );
    app_emitter.devtools = devtools;
    app_emitter.source_maps = devtools;
    app_emitter.emit_program(&app_program);

    let mut chunks = Vec::new();
    let mut app_exports = Vec::<String>::new();
    let moved_chunk_files = chunk_modules
        .iter()
        .map(|(_, path, export, symbol)| {
            let source = web_route_module_source(project_dir, program, path);
            (
                symbol.clone(),
                (web_chunk_file_name(path, export, &source), path.clone()),
            )
        })
        .collect::<HashMap<_, _>>();
    let mut chunk_source_mappings = HashMap::<String, (Vec<WebSourceMapping>, usize, usize)>::new();
    for (_, module_path, export_name, symbol) in chunk_modules {
        let Some(module) = program
            .module_graph
            .iter()
            .find(|module| module.path == module_path)
        else {
            continue;
        };
        let mut chunk_program = program.clone();
        chunk_program.items = module
            .item_range
            .clone()
            .filter_map(|index| program.items.get(index).cloned())
            .collect();
        let mut chunk_module = module.clone();
        chunk_module.item_range = 0..chunk_program.items.len();
        chunk_program.module_graph = vec![chunk_module];
        chunk_program.exports.clear();
        let mut chunk_emitter = WebEmitter::new(
            component_styles.clone(),
            String::new(),
            public_env.clone(),
            project_dir,
        );
        chunk_emitter.source_maps = devtools;
        chunk_emitter.emit_program(&chunk_program);
        let source_mappings = chunk_emitter.source_mappings.clone();
        let Some(body) = chunk_emitter.output.strip_prefix(WEB_RUNTIME_PREAMBLE) else {
            return Err(format!(
                "internal: runtime preamble missing while emitting route chunk `{module_path}`"
            ));
        };
        let runtime_names = web_runtime_export_names();
        let mut app_imports = Vec::<String>::new();
        let mut dependency_imports = Vec::<String>::new();
        for name in &runtime_names {
            if web_contains_identifier(body, name) {
                app_imports.push(name.clone());
            }
        }
        for candidate in program
            .module_graph
            .iter()
            .flat_map(|candidate| candidate.exports.iter())
        {
            if candidate.target == symbol || !web_contains_identifier(body, &candidate.target) {
                continue;
            }
            if let Some((file, dependency_path)) = moved_chunk_files.get(&candidate.target) {
                if dependency_path != &module_path {
                    dependency_imports.push(format!(
                        "import {{ {} }} from \"./{}\";\n",
                        candidate.target, file
                    ));
                }
                continue;
            }
            if web_contains_identifier(&app_emitter.output, &candidate.target) {
                if !app_exports.contains(&candidate.target)
                    && !app_emitter
                        .output
                        .contains(&format!("export const {} =", candidate.target))
                {
                    app_exports.push(candidate.target.clone());
                }
                app_imports.push(candidate.target.clone());
            }
        }
        app_imports.sort();
        app_imports.dedup();
        dependency_imports.sort();
        dependency_imports.dedup();
        let app_import_line = if app_imports.is_empty() {
            String::new()
        } else {
            format!(
                "import {{ {} }} from \"../app.js\";\n",
                app_imports.join(", ")
            )
        };
        let source_prefix = format!("{app_import_line}{}", dependency_imports.concat());
        let removed_source_lines = WEB_RUNTIME_PREAMBLE
            .bytes()
            .filter(|byte| *byte == b'\n')
            .count()
            + 1;
        let added_source_lines = source_prefix.bytes().filter(|byte| *byte == b'\n').count();
        chunk_source_mappings.insert(
            module_path.clone(),
            (source_mappings, removed_source_lines, added_source_lines),
        );
        let module_source = web_route_module_source(project_dir, program, &module_path);
        let file_name = web_chunk_file_name(&module_path, &export_name, &module_source);
        let css_source = component_styles.get(&export_name).cloned();
        let css_file_name = css_source
            .as_ref()
            .map(|css| web_chunk_css_file_name(&module_path, &export_name, css.as_bytes()));
        let rewritten = app_emitter.output.replace(
            &format!("get component() {{ return {symbol}; }}"),
            &format!(
                "get component() {{ return __tyrus_lazy_{}; }}",
                chunks.len()
            ),
        );
        app_emitter.output = rewritten;
        let source = format!("{source_prefix}{body}\nexport {{ {symbol} as {export_name} }};\n");
        chunks.push(WebChunk {
            file_name,
            css_file_name,
            css_source,
            module_path,
            export_name,
            symbol,
            source,
            source_map: None,
        });
    }
    let chunk_names = chunks
        .iter()
        .map(|chunk| {
            let mut normalized_source = chunk.source.clone();
            for dependency in &chunks {
                let import_path = format!("./{}", dependency.file_name);
                let stable_reference = format!(
                    "./@lazy/{}:{}",
                    dependency.module_path, dependency.export_name
                );
                normalized_source = normalized_source.replace(&import_path, &stable_reference);
            }
            (
                chunk.file_name.clone(),
                web_chunk_file_name(
                    &chunk.module_path,
                    &chunk.export_name,
                    normalized_source.as_bytes(),
                ),
            )
        })
        .collect::<Vec<_>>();
    for chunk in &mut chunks {
        for (old_name, new_name) in &chunk_names {
            chunk.source = chunk
                .source
                .replace(&format!("./{old_name}"), &format!("./{new_name}"));
        }
        if let Some((_, new_name)) = chunk_names
            .iter()
            .find(|(old_name, _)| old_name == &chunk.file_name)
        {
            chunk.file_name = new_name.clone();
        }
    }
    if devtools {
        for chunk in &mut chunks {
            let Some((mappings, removed_lines, added_lines)) =
                chunk_source_mappings.get(&chunk.module_path)
            else {
                continue;
            };
            let adjusted = mappings
                .iter()
                .cloned()
                .map(|mut mapping| {
                    mapping.generated_line =
                        mapping.generated_line.saturating_sub(*removed_lines) + *added_lines;
                    mapping
                })
                .collect::<Vec<_>>();
            let map = source_map::build(&chunk.file_name, project_dir, &adjusted);
            if let Some(map) = &map {
                attach_source_map(
                    &mut chunk.source,
                    &format!("chunks/{}", chunk.file_name),
                    &format!("{}.map", chunk.file_name),
                    map,
                )?;
            }
            chunk.source_map = map;
        }
    }
    if !app_exports.is_empty() {
        app_emitter
            .output
            .push_str(&format!("\nexport {{ {} }};\n", app_exports.join(", ")));
    }
    let mut lazy_proxies = String::new();
    for (index, chunk) in chunks.iter().enumerate() {
        let export = chunk.export_name.as_str();
        let css_load = chunk.css_file_name.as_ref().map_or_else(
            || "Promise.resolve()".to_string(),
            |file| format!("__tyrus_load_chunk_css({file:?})"),
        );
        lazy_proxies.push_str(&format!(r#"
const [__tyrus_lazy_read_{index}, __tyrus_lazy_write_{index}] = signal({{ status: "idle", component: null, error: null }});
let __tyrus_lazy_promise_{index} = null;
const __tyrus_lazy_load_{index} = () => {{
  if (!__tyrus_lazy_promise_{index}) __tyrus_lazy_promise_{index} = Promise.all([import("./chunks/{file}"), {css_load}]).then(([module]) => {{
    const component = module[{export:?}];
    __tyrus_lazy_write_{index}({{ status: "loaded", component, error: null }});
    return component;
  }}).catch((error) => {{
    __tyrus_lazy_promise_{index} = null;
    __tyrus_lazy_write_{index}({{ status: "error", component: null, error }});
    throw error;
  }});
  return __tyrus_lazy_promise_{index};
}};
const __tyrus_lazy_{index} = (props) => {{
  let started = false;
  return () => {{
    const state = __tyrus_lazy_read_{index}();
    if (state.status === "idle" && !started) {{
      started = true;
      __tyrus_lazy_write_{index}({{ status: "loading", component: null, error: null }});
      __tyrus_lazy_load_{index}().catch(() => {{}});
    }}
    if (state.status === "loaded" && state.component) return h(state.component, props || {{}});
    if (state.status === "error") return h("div", {{ role: "alert", class: "tyrus-route-load-error" }}, "Unable to load this page. ", h("button", {{ type: "button", onClick: () => {{ started = false; __tyrus_lazy_write_{index}({{ status: "idle", component: null, error: null }}); }} }}, "Retry"));
    return h("div", {{ role: "status", class: "tyrus-route-loading" }}, "Loading page…");
  }};
}};
__tyrus_lazy_{index}.__tyrusPrefetch = () => {{ __tyrus_lazy_write_{index}({{ status: "loading", component: null, error: null }}); __tyrus_lazy_load_{index}().catch(() => {{}}); }};
"#, file = chunk.file_name));
    }
    if chunks.iter().any(|chunk| chunk.css_file_name.is_some()) {
        let css_loader = r#"
const __tyrus_chunk_css_promises = new Map();
function __tyrus_load_chunk_css(file) {
  if (typeof document === "undefined") return Promise.resolve();
  if (__tyrus_chunk_css_promises.has(file)) return __tyrus_chunk_css_promises.get(file);
  const promise = new Promise((resolve, reject) => {
    const link = document.createElement("link");
    link.rel = "stylesheet";
    link.href = new URL("./chunks/" + file, import.meta.url).href;
    link.dataset.tyrusChunkCss = file;
    link.onload = () => resolve();
    link.onerror = () => { link.remove(); __tyrus_chunk_css_promises.delete(file); reject(new Error("Could not load route stylesheet")); };
    document.head.appendChild(link);
  });
  __tyrus_chunk_css_promises.set(file, promise);
  return promise;
}
"#;
        app_emitter.insert_with_source_shift(0, css_loader);
    }
    if !lazy_proxies.is_empty() {
        let main_call = "if (typeof main === 'function') {\n  main();\n}";
        if let Some(index) = app_emitter.output.find(main_call) {
            app_emitter.insert_with_source_shift(index, &lazy_proxies);
        } else {
            app_emitter.output.push_str(&lazy_proxies);
        }
    }
    let source_map = if devtools {
        source_map::build("app.js", project_dir, &app_emitter.source_mappings)
    } else {
        None
    };
    if let Some(source_map) = &source_map {
        attach_source_map(&mut app_emitter.output, "app.js", "app.js.map", source_map)?;
    }
    Ok(WebBundle {
        app_js: app_emitter.output,
        css: app_css,
        chunks,
        source_map,
    })
}

fn web_contains_identifier(source: &str, identifier: &str) -> bool {
    if identifier.is_empty() {
        return false;
    }
    source.match_indices(identifier).any(|(start, _)| {
        let before = source[..start].chars().next_back();
        let after = source[start + identifier.len()..].chars().next();
        !before.is_some_and(|ch| ch == '_' || ch == '$' || ch.is_ascii_alphanumeric())
            && !after.is_some_and(|ch| ch == '_' || ch == '$' || ch.is_ascii_alphanumeric())
    })
}

fn web_chunk_file_name(module_path: &str, export_name: &str, source: &[u8]) -> String {
    let stem = Path::new(module_path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("route");
    let key = format!("{module_path}:{export_name}");
    let hash = key
        .bytes()
        .chain(source.iter().copied())
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        });
    format!("{stem}-{hash:016x}.js")
}

fn web_chunk_css_file_name(module_path: &str, export_name: &str, css: &[u8]) -> String {
    web_chunk_file_name(module_path, &format!("{export_name}-style"), css).replace(".js", ".css")
}

fn combine_web_css(global_css: &str, scoped_css: &str) -> String {
    match (global_css.trim().is_empty(), scoped_css.trim().is_empty()) {
        (true, _) => scoped_css.to_string(),
        (_, true) => global_css.to_string(),
        _ => format!("{global_css}\n\n{scoped_css}"),
    }
}

fn web_route_module_source(project_dir: &Path, program: &Program, module_path: &str) -> Vec<u8> {
    if let Ok(source) = std::fs::read(project_dir.join(module_path)) {
        return source;
    }
    program
        .module_graph
        .iter()
        .find(|module| module.path == module_path)
        .map(|module| {
            module
                .item_range
                .clone()
                .filter_map(|index| program.items.get(index))
                .map(|item| format!("{item:?}"))
                .collect::<Vec<_>>()
                .join("\n")
                .into_bytes()
        })
        .unwrap_or_default()
}

fn web_runtime_export_names() -> Vec<String> {
    WEB_RUNTIME_PREAMBLE
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("export ")?;
            let rest = rest
                .strip_prefix("function ")
                .or_else(|| rest.strip_prefix("async function "))
                .or_else(|| rest.strip_prefix("const "))?;
            Some(rest.split(['(', '=', ' ', '{']).next()?.trim().to_string())
        })
        .filter(|name| !name.is_empty())
        .collect()
}

#[cfg(test)]
pub fn emit_module_graph_manifest(program: &Program) -> Result<String, String> {
    emit_module_graph_manifest_with_chunks(program, &[])
}

pub fn emit_module_graph_manifest_with_chunks(
    program: &Program,
    chunks: &[WebChunk],
) -> Result<String, String> {
    let mut modules = program.module_graph.iter().collect::<Vec<_>>();
    modules.sort_by(|left, right| left.path.cmp(&right.path));
    let manifest = serde_json::json!({
        "version": 3,
        "entry": "app.js",
        "dynamicImports": chunks.iter().map(|chunk| serde_json::json!({
            "from": "app.js",
            "to": chunk.module_path,
            "file": format!("chunks/{}", chunk.file_name),
            "css": chunk.css_file_name.as_ref().map(|file| format!("chunks/{file}"))
        })).collect::<Vec<_>>(),
        "lazyChunks": chunks.iter().map(|chunk| serde_json::json!({
            "file": format!("chunks/{}", chunk.file_name),
            "module": chunk.module_path,
            "export": chunk.export_name,
            "symbol": chunk.symbol,
            "css": chunk.css_file_name.as_ref().map(|file| format!("chunks/{file}"))
        })).collect::<Vec<_>>(),
        "modules": modules.into_iter().map(|module| {
            let mut imports = module.imports.iter().collect::<Vec<_>>();
            imports.sort_by(|left, right| {
                left.source.cmp(&right.source)
                    .then_with(|| left.resolved_path.cmp(&right.resolved_path))
            });
            serde_json::json!({
                "path": module.path,
                "items": { "start": module.item_range.start, "end": module.item_range.end },
                "imports": imports.into_iter().map(|import| serde_json::json!({
                    "source": import.source,
                    "resolved": import.resolved_path,
                    "typeOnly": import.is_type_only
                })).collect::<Vec<_>>(),
                "exports": module.exports.iter().map(|export| serde_json::json!({
                    "name": export.name,
                    "symbol": export.target
                })).collect::<Vec<_>>()
            })
        }).collect::<Vec<_>>()
    });
    serde_json::to_string_pretty(&manifest)
        .map_err(|error| format!("error: could not serialize web module graph: {error}"))
}

struct WebEmitter {
    output: String,
    signals: HashSet<String>,
    resources: HashSet<String>,
    signal_setters: Vec<(String, String)>,
    exported_names: HashSet<String>,
    component_styles: HashMap<String, String>,
    all_scoped_css: String,
    current_component: Option<String>,
    public_env: HashMap<String, String>,
    devtools: bool,
    source_maps: bool,
    source_root: PathBuf,
    current_source_path: Option<String>,
    source_mappings: Vec<WebSourceMapping>,
    source_cache: HashMap<String, String>,
}

fn emit_env_literal(expr: &Expr) -> Option<String> {
    match expr.kind() {
        ExprKind::StrLit(value) => serde_json::to_string(value).ok(),
        ExprKind::BoolLit(value) => Some(value.to_string()),
        ExprKind::IntLit(value) => Some(value.to_string()),
        ExprKind::FloatLit(value) => Some(value.text().to_string()),
        _ => None,
    }
}

fn is_process_env_expr(expr: &Expr) -> bool {
    matches!(
        expr.kind(),
        ExprKind::FieldAccess { object, field }
            if field == "env" && matches!(object.kind(), ExprKind::Ident(name) if name == "process")
    )
}

impl WebEmitter {
    fn new(
        component_styles: HashMap<String, String>,
        all_scoped_css: String,
        public_env: HashMap<String, String>,
        source_root: &Path,
    ) -> Self {
        Self {
            output: String::new(),
            signals: HashSet::new(),
            resources: HashSet::new(),
            signal_setters: Vec::new(),
            exported_names: HashSet::new(),
            component_styles,
            all_scoped_css,
            current_component: None,
            public_env,
            devtools: false,
            source_maps: false,
            source_root: source_root.to_path_buf(),
            current_source_path: None,
            source_mappings: Vec::new(),
            source_cache: HashMap::new(),
        }
    }

    fn clone_context(&self) -> Self {
        Self {
            output: String::new(),
            signals: self.signals.clone(),
            resources: self.resources.clone(),
            signal_setters: self.signal_setters.clone(),
            exported_names: self.exported_names.clone(),
            component_styles: self.component_styles.clone(),
            all_scoped_css: self.all_scoped_css.clone(),
            current_component: self.current_component.clone(),
            public_env: self.public_env.clone(),
            devtools: self.devtools,
            source_maps: self.source_maps,
            source_root: self.source_root.clone(),
            current_source_path: self.current_source_path.clone(),
            source_mappings: self.source_mappings.clone(),
            source_cache: self.source_cache.clone(),
        }
    }

    fn record_source_mapping(&mut self, span: Span) {
        if !self.source_maps {
            return;
        }
        let Some(source_path) = self.current_source_path.clone() else {
            return;
        };
        if !self.source_cache.contains_key(&source_path) {
            let Ok(source) = std::fs::read_to_string(self.source_root.join(&source_path)) else {
                return;
            };
            self.source_cache.insert(source_path.clone(), source);
        }
        let Some(source) = self.source_cache.get(&source_path) else {
            return;
        };
        let (source_line, source_column) = source_map::source_position(source, span.start);
        let (generated_line, generated_column) =
            source_map::source_position(&self.output, self.output.len());
        self.source_mappings.push(WebSourceMapping {
            generated_line,
            generated_column,
            source: source_path,
            source_line,
            source_column,
        });
    }

    fn insert_with_source_shift(&mut self, index: usize, inserted: &str) {
        let (line, column) = source_map::source_position(&self.output[..index], index);
        let inserted_lines = inserted.bytes().filter(|byte| *byte == b'\n').count();
        for mapping in &mut self.source_mappings {
            if mapping.generated_line > line
                || mapping.generated_line == line && mapping.generated_column >= column
            {
                mapping.generated_line += inserted_lines;
                if inserted_lines == 0 && mapping.generated_line == line {
                    mapping.generated_column += inserted.chars().count();
                }
            }
        }
        self.output.insert_str(index, inserted);
    }

    fn emit_program(&mut self, program: &Program) {
        if self.devtools {
            self.output.push_str(&web_runtime_preamble_with_devtools());
        } else {
            self.output.push_str(WEB_RUNTIME_PREAMBLE);
        }
        self.output.push('\n');

        for export_decl in &program.exports {
            if let Some(name) = export_decl.exported_name() {
                self.exported_names.insert(name.to_string());
            }
        }

        let mut has_main = false;

        for (index, item) in program.items.iter().enumerate() {
            if let Some(module) = program
                .module_graph
                .iter()
                .find(|module| module.item_range.contains(&index))
            {
                let path = Path::new(&module.path);
                let relative = path.strip_prefix(&self.source_root).unwrap_or(path);
                let normalized = relative.to_string_lossy().replace('\\', "/");
                if !normalized.starts_with("../") && !Path::new(&normalized).is_absolute() {
                    self.current_source_path = Some(normalized);
                }
            }
            self.record_source_mapping(item.span());
            match item {
                Item::InterfaceDecl { .. }
                | Item::BehaviorInterfaceDecl { .. }
                | Item::TypeAlias { .. } => {}

                Item::EnumDecl { name, members, .. } => {
                    self.output
                        .push_str(&format!("export const {name} = Object.freeze({{\n"));
                    for (i, m) in members.iter().enumerate() {
                        let val = match &m.value {
                            Some(expr) => self.emit_expr_to_string(expr),
                            None => i.to_string(),
                        };
                        self.output.push_str(&format!("  {}: {val},\n", m.name));
                    }
                    self.output.push_str("});\n\n");
                }

                Item::FnDecl {
                    name,
                    is_async,
                    params,
                    body,
                    ..
                } => {
                    if name == "main" {
                        has_main = true;
                    }
                    let is_exported = self.exported_names.contains(name) || name == "main";
                    let prefix = if is_exported { "export " } else { "" };
                    let async_prefix = if *is_async { "async " } else { "" };
                    let param_names: Vec<String> = params
                        .iter()
                        .map(|p| match &p.pattern {
                            ParamPattern::Name(b) => b.clone(),
                            ParamPattern::Array(names) => format!("[{}]", names.join(", ")),
                            ParamPattern::Object(names) => format!("{{ {} }}", names.join(", ")),
                        })
                        .collect();
                    let params_str = param_names.join(", ");
                    self.output.push_str(&format!(
                        "{prefix}const {name} = {async_prefix}({params_str}) => {{\n"
                    ));

                    let prev_comp = self.current_component.clone();
                    let matched_comp = self
                        .component_styles
                        .keys()
                        .find(|k| name == *k || name.ends_with(&format!("_{k}")))
                        .cloned();
                    if matched_comp.is_some() {
                        self.current_component = matched_comp;
                    }

                    let outer_signals = self.signals.clone();
                    let outer_resources = self.resources.clone();
                    let outer_setters = self.signal_setters.clone();

                    for stmt in body {
                        self.emit_stmt(stmt, "  ");
                    }

                    self.signals = outer_signals;
                    self.resources = outer_resources;
                    self.signal_setters = outer_setters;
                    self.current_component = prev_comp;

                    self.output.push_str("};\n\n");
                }

                Item::Stmt(stmt) => {
                    self.emit_stmt(stmt, "");
                }
            }
        }

        if !self.all_scoped_css.is_empty() {
            let escaped_css =
                serde_json::to_string(&self.all_scoped_css).unwrap_or_else(|_| "\"\"".to_string());
            self.output.push_str(&format!(
                r#"
if (typeof document !== 'undefined') {{
  const existingStyle = document.querySelector('style[data-tyrus-scoped]');
  if (!existingStyle) {{
    const styleEl = document.createElement('style');
    styleEl.setAttribute('data-tyrus-scoped', '');
    styleEl.textContent = {escaped_css};
    document.head.appendChild(styleEl);
  }}
}}
"#
            ));
        }

        if has_main {
            self.output
                .push_str("\nif (typeof main === 'function') {\n  main();\n}\n");
        }
    }

    fn emit_stmt(&mut self, stmt: &Stmt, indent: &str) {
        self.record_source_mapping(stmt.span);
        match &stmt.kind {
            StmtKind::VarDecl {
                mutable,
                name,
                value,
                onfail,
                ..
            } => {
                let kw = if *mutable { "let" } else { "const" };
                let is_computed_call = match value {
                    Some(v) => match &v.kind {
                        ExprKind::FnCall { callee, .. } => {
                            callee == "computed" || callee == "__tyrus_web_computed"
                        }
                        _ => false,
                    },
                    None => false,
                };
                let is_resource_call = match value {
                    Some(v) => match &v.kind {
                        ExprKind::FnCall { callee, .. } => {
                            callee == "resource" || callee == "__tyrus_web_resource"
                        }
                        _ => false,
                    },
                    None => false,
                };
                if is_computed_call || is_resource_call {
                    self.signals.insert(name.clone());
                    if is_resource_call {
                        self.resources.insert(name.clone());
                    }
                }
                let val_str = match value {
                    Some(v) => self.emit_expr_to_string(v),
                    None => "undefined".to_string(),
                };
                if let Some(onfail) = onfail {
                    let result_name = format!("__tyrus_result_at_{}", stmt.span.start);
                    self.output.push_str(&format!(
                        "{indent}const {result_name} = {val_str};\n{indent}if ({result_name}.tag === 1) {{\n"
                    ));
                    let nested_indent = format!("{indent}  ");
                    self.output.push_str(&format!(
                        "{nested_indent}const {name} = {result_name}.error;\n"
                    ));
                    match &onfail.handler {
                        OnFailHandler::Expr(handler) => {
                            let handler = self.emit_expr_to_string(handler);
                            self.output
                                .push_str(&format!("{nested_indent}{handler};\n"));
                        }
                        OnFailHandler::Block(handler) => {
                            for statement in handler {
                                self.emit_stmt(statement, &nested_indent);
                            }
                        }
                    }
                    let handler_returns = matches!(
                        &onfail.handler,
                        OnFailHandler::Block(statements)
                            if statements
                                .last()
                                .is_some_and(|statement| matches!(statement.kind, StmtKind::Return(_)))
                    );
                    if !handler_returns {
                        self.output.push_str(&format!("{nested_indent}return;\n"));
                    }
                    self.output.push_str(&format!(
                        "{indent}}}\n{indent}{kw} {name} = {result_name}.value;\n"
                    ));
                } else {
                    self.output
                        .push_str(&format!("{indent}{kw} {name} = {val_str};\n"));
                }
            }

            StmtKind::ArrayDestructure {
                mutable,
                bindings,
                value,
            } => {
                let kw = if *mutable { "let" } else { "const" };
                let is_signal_call = match &value.kind {
                    ExprKind::FnCall { callee, .. } => {
                        callee == "signal" || callee == "__tyrus_web_signal_new"
                    }
                    _ => false,
                };
                let is_resource_call = match &value.kind {
                    ExprKind::FnCall { callee, .. } => {
                        callee == "resource" || callee == "__tyrus_web_resource"
                    }
                    _ => false,
                };
                let is_transition_call = match &value.kind {
                    ExprKind::FnCall { callee, .. } => {
                        callee == "transition" || callee == "__tyrus_web_transition"
                    }
                    _ => false,
                };

                let names: Vec<String> = bindings
                    .iter()
                    .map(|b| {
                        if b.discarded {
                            "_".to_string()
                        } else {
                            b.name.clone()
                        }
                    })
                    .collect();

                if is_signal_call && names.len() == 2 {
                    let sig_name = names[0].clone();
                    let setter_name = names[1].clone();
                    self.signals.insert(sig_name.clone());
                    self.signal_setters.push((sig_name, setter_name));
                }

                if is_resource_call && !names.is_empty() {
                    let res_name = names[0].clone();
                    self.signals.insert(res_name.clone());
                    self.resources.insert(res_name);
                }

                if is_transition_call && !names.is_empty() {
                    let pending_name = names[0].clone();
                    self.signals.insert(pending_name);
                }

                let names_str = names.join(", ");
                let val_str = self.emit_expr_to_string(value);
                self.output
                    .push_str(&format!("{indent}{kw} [{names_str}] = {val_str};\n"));
            }

            StmtKind::ObjectDestructure {
                mutable,
                bindings,
                value,
            } => {
                let kw = if *mutable { "let" } else { "const" };
                let names: Vec<String> = bindings
                    .iter()
                    .map(|b| {
                        if b.discarded {
                            "_".to_string()
                        } else {
                            b.name.clone()
                        }
                    })
                    .collect();
                let names_str = names.join(", ");
                let val_str = self.emit_expr_to_string(value);
                self.output
                    .push_str(&format!("{indent}{kw} {{ {names_str} }} = {val_str};\n"));
            }

            StmtKind::Assign { name, op, value } => {
                let maybe_setter = self
                    .signal_setters
                    .iter()
                    .find(|(s, _)| s == name)
                    .map(|(_, s)| s.clone());
                if let Some(setter) = maybe_setter {
                    let val_str = self.emit_expr_to_string(value);
                    let setter_call = match op {
                        AssignOp::Assign => format!("{setter}({val_str})"),
                        AssignOp::AddAssign => format!("{setter}({name}() + {val_str})"),
                        AssignOp::SubAssign => format!("{setter}({name}() - {val_str})"),
                        AssignOp::MulAssign => format!("{setter}({name}() * {val_str})"),
                        AssignOp::DivAssign => format!("{setter}({name}() / {val_str})"),
                        _ => format!("{setter}({val_str})"),
                    };
                    self.output.push_str(&format!("{indent}{setter_call};\n"));
                } else {
                    let op_str = match op {
                        AssignOp::Assign => "=",
                        AssignOp::AddAssign => "+=",
                        AssignOp::SubAssign => "-=",
                        AssignOp::MulAssign => "*=",
                        AssignOp::DivAssign => "/=",
                        AssignOp::ModAssign => "%=",
                        AssignOp::PowAssign => "**=",
                        AssignOp::AndAssign => "&&=",
                        AssignOp::OrAssign => "||=",
                        AssignOp::NullCoalesceAssign => "??=",
                        AssignOp::BitAndAssign => "&=",
                        AssignOp::BitOrAssign => "|=",
                        AssignOp::BitXorAssign => "^=",
                        AssignOp::ShlAssign => "<<=",
                        AssignOp::ShrAssign => ">>=",
                        AssignOp::UShrAssign => ">>>=",
                    };
                    let val_str = self.emit_expr_to_string(value);
                    self.output
                        .push_str(&format!("{indent}{name} {op_str} {val_str};\n"));
                }
            }

            StmtKind::IndexAssign { name, index, value } => {
                let idx_str = self.emit_expr_to_string(index);
                let val_str = self.emit_expr_to_string(value);
                self.output
                    .push_str(&format!("{indent}{name}[{idx_str}] = {val_str};\n"));
            }

            StmtKind::FieldAssign {
                object,
                field,
                op,
                value,
            } => {
                let obj_str = self.emit_expr_to_string(object);
                let val_str = self.emit_expr_to_string(value);
                let op_str = match op {
                    AssignOp::Assign => "=",
                    AssignOp::AddAssign => "+=",
                    AssignOp::SubAssign => "-=",
                    AssignOp::MulAssign => "*=",
                    AssignOp::DivAssign => "/=",
                    _ => "=",
                };
                self.output
                    .push_str(&format!("{indent}{obj_str}.{field} {op_str} {val_str};\n"));
            }

            StmtKind::Return(expr) => match expr {
                Some(e) => {
                    let val_str = self.emit_expr_to_string(e);
                    self.output
                        .push_str(&format!("{indent}return {val_str};\n"));
                }
                None => {
                    self.output.push_str(&format!("{indent}return;\n"));
                }
            },

            StmtKind::Expr(expr) => {
                if let ExprKind::If {
                    cond,
                    then_block,
                    else_block,
                } = &expr.kind
                {
                    let cond_str = self.emit_expr_to_string(cond);
                    self.output
                        .push_str(&format!("{indent}if ({cond_str}) {{\n"));
                    let nested_indent = format!("{indent}  ");
                    for s in then_block {
                        self.emit_stmt(s, &nested_indent);
                    }
                    if let Some(eb) = else_block {
                        self.output.push_str(&format!("{indent}}} else {{\n"));
                        for s in eb {
                            self.emit_stmt(s, &nested_indent);
                        }
                    }
                    self.output.push_str(&format!("{indent}}}\n"));
                    return;
                }
                let expr_str = self.emit_expr_to_string(expr);
                self.output.push_str(&format!("{indent}{expr_str};\n"));
            }

            StmtKind::TryCatch {
                try_body,
                catch_binding,
                catch_body,
                finally_body,
                ..
            } => {
                self.output.push_str(&format!("{indent}try {{\n"));
                let nested_indent = format!("{indent}  ");
                for statement in try_body {
                    self.emit_stmt(statement, &nested_indent);
                }
                self.output
                    .push_str(&format!("{indent}}} catch ({catch_binding}) {{\n"));
                for statement in catch_body {
                    self.emit_stmt(statement, &nested_indent);
                }
                if let Some(finally_body) = finally_body {
                    self.output.push_str(&format!("{indent}}} finally {{\n"));
                    for statement in finally_body {
                        self.emit_stmt(statement, &nested_indent);
                    }
                }
                self.output.push_str(&format!("{indent}}}\n"));
            }

            StmtKind::While { cond, body } => {
                let cond_str = self.emit_expr_to_string(cond);
                self.output
                    .push_str(&format!("{indent}while ({cond_str}) {{\n"));
                let nested_indent = format!("{indent}  ");
                for s in body {
                    self.emit_stmt(s, &nested_indent);
                }
                self.output.push_str(&format!("{indent}}}\n"));
            }

            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => {
                let mut init_sub = self.clone_context();
                init_sub.emit_stmt(init, "");
                let init_str = init_sub.output.trim().trim_end_matches(';');
                let cond_str = self.emit_expr_to_string(cond);
                let mut update_sub = self.clone_context();
                update_sub.emit_stmt(update, "");
                let update_str = update_sub.output.trim().trim_end_matches(';');
                self.output.push_str(&format!(
                    "{indent}for ({init_str}; {cond_str}; {update_str}) {{\n"
                ));
                let nested_indent = format!("{indent}  ");
                for s in body {
                    self.emit_stmt(s, &nested_indent);
                }
                self.output.push_str(&format!("{indent}}}\n"));
            }

            StmtKind::ForOf {
                mutable,
                name,
                iterable,
                body,
            } => {
                let kw = if *mutable { "let" } else { "const" };
                let iter_str = self.emit_expr_to_string(iterable);
                self.output
                    .push_str(&format!("{indent}for ({kw} {name} of {iter_str}) {{\n"));
                let nested_indent = format!("{indent}  ");
                for s in body {
                    self.emit_stmt(s, &nested_indent);
                }
                self.output.push_str(&format!("{indent}}}\n"));
            }

            _ => {}
        }
    }

    fn emit_expr_to_string(&mut self, expr: &Expr) -> String {
        match &expr.kind {
            ExprKind::StrLit(s) => serde_json::to_string(s).unwrap_or_else(|_| format!("\"{s}\"")),
            ExprKind::IntLit(n) => n.to_string(),
            ExprKind::UIntLit(n) => n.to_string(),
            ExprKind::FloatLit(f) => f.text().to_string(),
            ExprKind::DecimalLit(d) => d.text().to_string(),
            ExprKind::BoolLit(b) => if *b { "true" } else { "false" }.to_string(),
            ExprKind::Null | ExprKind::None => "null".to_string(),

            ExprKind::Ident(name) => {
                if self.signals.contains(name) {
                    format!("{name}()")
                } else {
                    name.clone()
                }
            }

            ExprKind::PostfixIncr(inner) => {
                if let ExprKind::Ident(name) = &inner.kind {
                    if let Some(setter) = self
                        .signal_setters
                        .iter()
                        .find(|(s, _)| s == name)
                        .map(|(_, s)| s.clone())
                    {
                        return format!("{setter}({name}() + 1)");
                    }
                }
                let inner_str = self.emit_expr_to_string(inner);
                format!("{inner_str}++")
            }

            ExprKind::PostfixDecr(inner) => {
                if let ExprKind::Ident(name) = &inner.kind {
                    if let Some(setter) = self
                        .signal_setters
                        .iter()
                        .find(|(s, _)| s == name)
                        .map(|(_, s)| s.clone())
                    {
                        return format!("{setter}({name}() - 1)");
                    }
                }
                let inner_str = self.emit_expr_to_string(inner);
                format!("{inner_str}--")
            }

            ExprKind::PrefixIncr(inner) => {
                if let ExprKind::Ident(name) = &inner.kind {
                    if let Some(setter) = self
                        .signal_setters
                        .iter()
                        .find(|(s, _)| s == name)
                        .map(|(_, s)| s.clone())
                    {
                        return format!("{setter}({name}() + 1)");
                    }
                }
                let inner_str = self.emit_expr_to_string(inner);
                format!("++{inner_str}")
            }

            ExprKind::PrefixDecr(inner) => {
                if let ExprKind::Ident(name) = &inner.kind {
                    if let Some(setter) = self
                        .signal_setters
                        .iter()
                        .find(|(s, _)| s == name)
                        .map(|(_, s)| s.clone())
                    {
                        return format!("{setter}({name}() - 1)");
                    }
                }
                let inner_str = self.emit_expr_to_string(inner);
                format!("--{inner_str}")
            }

            ExprKind::BinOp { op, left, right } => {
                let left_str = self.emit_expr_to_string(left);
                let right_str = self.emit_expr_to_string(right);
                let op_str = match op {
                    BinOp::Add => "+",
                    BinOp::Sub => "-",
                    BinOp::Mul => "*",
                    BinOp::Div => "/",
                    BinOp::Mod => "%",
                    BinOp::Pow => "**",
                    BinOp::Eq => "===",
                    BinOp::Neq => "!==",
                    BinOp::Lt => "<",
                    BinOp::Lte => "<=",
                    BinOp::Gt => ">",
                    BinOp::Gte => ">=",
                    BinOp::And => "&&",
                    BinOp::Or => "||",
                    BinOp::NullCoalesce => "??",
                    BinOp::BitAnd => "&",
                    BinOp::BitOr => "|",
                    BinOp::BitXor => "^",
                    BinOp::Shl => "<<",
                    BinOp::Shr => ">>",
                    BinOp::UShr => ">>>",
                };
                format!("({left_str} {op_str} {right_str})")
            }

            ExprKind::Not(inner) => {
                let inner_str = self.emit_expr_to_string(inner);
                format!("!({inner_str})")
            }

            ExprKind::Neg(inner) => {
                let inner_str = self.emit_expr_to_string(inner);
                format!("-({inner_str})")
            }

            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let cond_str = self.emit_expr_to_string(cond);
                let then_str = self.emit_expr_to_string(then_expr);
                let else_str = self.emit_expr_to_string(else_expr);
                format!("({cond_str} ? {then_str} : {else_str})")
            }

            ExprKind::FieldAccess { object, field } => {
                if is_process_env_expr(expr) {
                    return "__TYRUS_PRIVATE_ENV_ACCESS__".to_string();
                }
                if is_process_env_expr(object) {
                    return self
                        .public_env
                        .get(field)
                        .cloned()
                        .unwrap_or_else(|| "__TYRUS_PRIVATE_ENV_ACCESS__".to_string());
                }
                if let ExprKind::Ident(name) = &object.kind {
                    if self.resources.contains(name)
                        && (field == "loading"
                            || field == "error"
                            || field == "status"
                            || field == "mutate"
                            || field == "refetch")
                    {
                        return format!("{name}.{field}");
                    }
                }
                let obj_str = self.emit_expr_to_string(object);
                format!("{obj_str}.{field}")
            }

            ExprKind::OptionalFieldAccess { object, field } => {
                if let ExprKind::Ident(name) = &object.kind {
                    if self.resources.contains(name)
                        && (field == "loading"
                            || field == "error"
                            || field == "status"
                            || field == "mutate"
                            || field == "refetch")
                    {
                        return format!("{name}?.{field}");
                    }
                }
                let obj_str = self.emit_expr_to_string(object);
                format!("{obj_str}?.{field}")
            }

            ExprKind::IndexAccess { object, index } => {
                let obj_str = self.emit_expr_to_string(object);
                let idx_str = self.emit_expr_to_string(index);
                format!("{obj_str}[{idx_str}]")
            }

            ExprKind::FnCall { callee, args, .. } => {
                let args_str: Vec<String> = args
                    .iter()
                    .map(|a| {
                        if let ExprKind::PostfixIncr(inner) | ExprKind::PrefixIncr(inner) = &a.kind
                        {
                            if let ExprKind::Ident(name) = &inner.kind {
                                if self
                                    .signal_setters
                                    .iter()
                                    .any(|(s, setter)| s == name && setter == callee)
                                {
                                    return format!("{name}() + 1");
                                }
                            }
                        }
                        if let ExprKind::PostfixDecr(inner) | ExprKind::PrefixDecr(inner) = &a.kind
                        {
                            if let ExprKind::Ident(name) = &inner.kind {
                                if self
                                    .signal_setters
                                    .iter()
                                    .any(|(s, setter)| s == name && setter == callee)
                                {
                                    return format!("{name}() - 1");
                                }
                            }
                        }
                        self.emit_expr_to_string(a)
                    })
                    .collect();
                format!("{callee}({})", args_str.join(", "))
            }

            ExprKind::CallValue { callee, args, .. } => {
                let callee_str = self.emit_expr_to_string(callee);
                let args_str: Vec<String> = args
                    .iter()
                    .map(|a| {
                        if let ExprKind::PostfixIncr(inner) | ExprKind::PrefixIncr(inner) = &a.kind
                        {
                            if let ExprKind::Ident(name) = &inner.kind {
                                if self
                                    .signal_setters
                                    .iter()
                                    .any(|(s, setter)| s == name && setter == &callee_str)
                                {
                                    return format!("{name}() + 1");
                                }
                            }
                        }
                        if let ExprKind::PostfixDecr(inner) | ExprKind::PrefixDecr(inner) = &a.kind
                        {
                            if let ExprKind::Ident(name) = &inner.kind {
                                if self
                                    .signal_setters
                                    .iter()
                                    .any(|(s, setter)| s == name && setter == &callee_str)
                                {
                                    return format!("{name}() - 1");
                                }
                            }
                        }
                        self.emit_expr_to_string(a)
                    })
                    .collect();
                format!("{callee_str}({})", args_str.join(", "))
            }

            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            } => {
                let obj_str = self.emit_expr_to_string(object);
                if method == "copy" && args.is_empty() {
                    return obj_str;
                }
                let args_str: Vec<String> =
                    args.iter().map(|a| self.emit_expr_to_string(a)).collect();
                format!("{obj_str}.{method}({})", args_str.join(", "))
            }

            ExprKind::OptionalMethodCall {
                object,
                method,
                args,
                ..
            } => {
                let obj_str = self.emit_expr_to_string(object);
                let args_str: Vec<String> =
                    args.iter().map(|a| self.emit_expr_to_string(a)).collect();
                format!("{obj_str}?.{method}({})", args_str.join(", "))
            }

            ExprKind::ArrowFn {
                is_async,
                params,
                body,
                ..
            } => {
                let async_prefix = if *is_async { "async " } else { "" };
                let param_names: Vec<String> = params
                    .iter()
                    .map(|p| match &p.pattern {
                        ParamPattern::Name(b) => b.clone(),
                        ParamPattern::Array(names) => format!("[{}]", names.join(", ")),
                        ParamPattern::Object(names) => format!("{{ {} }}", names.join(", ")),
                    })
                    .collect();
                let params_str = param_names.join(", ");

                if body.len() == 1 {
                    if let StmtKind::Expr(e) = &body[0].kind {
                        let is_multistmt_if = match &e.kind {
                            ExprKind::If { then_block, .. } => {
                                then_block.len() > 1
                                    || then_block.iter().any(|s| {
                                        !matches!(
                                            &s.kind,
                                            StmtKind::Return(Some(_)) | StmtKind::Expr(_)
                                        )
                                    })
                            }
                            _ => false,
                        };
                        if !is_multistmt_if {
                            let e_str = self.emit_expr_to_string(e);
                            return format!("{async_prefix}({params_str}) => {e_str}");
                        }
                    }
                    if let StmtKind::Return(Some(e)) = &body[0].kind {
                        let e_str = self.emit_expr_to_string(e);
                        return format!("{async_prefix}({params_str}) => {e_str}");
                    }
                }

                let mut body_str = String::new();
                for s in body {
                    let mut sub = self.clone_context();
                    sub.emit_stmt(s, "  ");
                    body_str.push_str(&sub.output);
                }
                format!("{async_prefix}({params_str}) => {{\n{body_str}}}")
            }

            ExprKind::ObjectLit(fields) => {
                let field_strs: Vec<String> = fields
                    .iter()
                    .map(|(k, v)| {
                        let v_str = self.emit_expr_to_string(v);
                        format!("{k}: {v_str}")
                    })
                    .collect();
                format!("{{ {} }}", field_strs.join(", "))
            }

            ExprKind::ArrayLit(elements) => {
                let elem_strs: Vec<String> = elements
                    .iter()
                    .map(|e| self.emit_expr_to_string(e))
                    .collect();
                format!("[{}]", elem_strs.join(", "))
            }

            ExprKind::JsxElement(elem) => self.emit_jsx_element(elem),
            ExprKind::JsxFragment(frag) => self.emit_jsx_fragment(frag),

            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                let cond_str = self.emit_expr_to_string(cond);
                let then_val = then_block
                    .last()
                    .and_then(|s| match &s.kind {
                        StmtKind::Return(Some(e)) | StmtKind::Expr(e) => {
                            Some(self.emit_expr_to_string(e))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| "null".to_string());
                let else_val = else_block
                    .as_ref()
                    .and_then(|b| b.last())
                    .and_then(|s| match &s.kind {
                        StmtKind::Return(Some(e)) | StmtKind::Expr(e) => {
                            Some(self.emit_expr_to_string(e))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| "null".to_string());
                format!("({cond_str} ? {then_val} : {else_val})")
            }

            ExprKind::Await(inner) => {
                let inner_str = self.emit_expr_to_string(inner);
                format!("(await {inner_str})")
            }

            ExprKind::TypeAssert { value, .. } | ExprKind::ConstAssert(value) => {
                self.emit_expr_to_string(value)
            }

            ExprKind::Try(inner) | ExprKind::Unwrap(inner) => self.emit_expr_to_string(inner),

            ExprKind::TemplateLit(parts) => {
                let mut out = String::from("`");
                for part in parts {
                    match part {
                        TemplatePart::Text(t) => {
                            let escaped = t
                                .replace('\\', "\\\\")
                                .replace('`', "\\`")
                                .replace("${", "\\${");
                            out.push_str(&escaped);
                        }
                        TemplatePart::Expr(e, _) => {
                            let e_str = self.emit_expr_to_string(e);
                            out.push_str(&format!("${{{e_str}}}"));
                        }
                    }
                }
                out.push('`');
                out
            }

            ExprKind::Borrow { place, name, .. } => {
                if let Some(place_expr) = place {
                    self.emit_expr_to_string(place_expr)
                } else if self.signals.contains(name) {
                    format!("{name}()")
                } else {
                    name.clone()
                }
            }

            _ => "null".to_string(),
        }
    }

    fn emit_jsx_element(&mut self, elem: &JsxElement) -> String {
        let is_native_html = !elem.tag.starts_with(|c: char| c.is_ascii_uppercase())
            && !elem.tag.contains(|c: char| c.is_ascii_uppercase())
            && !elem.tag.starts_with("__tyrus_module_");

        let tag = if !is_native_html {
            elem.tag.clone()
        } else {
            format!("\"{}\"", elem.tag)
        };

        let mut props_strs = Vec::new();
        if let Some(comp) = &self.current_component {
            props_strs.push(format!("\"data-tyr\": \"{comp}\""));
        }
        for attr in &elem.attributes {
            let is_event = attr.name.starts_with("on");
            let is_bind = attr.name.starts_with("bind:");
            let key = if attr.name.contains(':') || attr.name.contains('-') || attr.name == "class"
            {
                format!("\"{}\"", attr.name)
            } else {
                attr.name.clone()
            };
            match &attr.value {
                Some(JsxAttributeValue::Str(s)) => {
                    let s_val = serde_json::to_string(s).unwrap_or_else(|_| format!("\"{s}\""));
                    props_strs.push(format!("{key}: {s_val}"));
                }
                Some(JsxAttributeValue::Expr(e)) => {
                    let e_str = self.emit_expr_to_string(e);
                    if is_event
                        || is_bind
                        || attr.name == "ref"
                        || matches!(e.kind, ExprKind::ArrowFn { .. })
                    {
                        props_strs.push(format!("{key}: {e_str}"));
                    } else if is_native_html {
                        props_strs.push(format!("{key}: () => ({e_str})"));
                    } else {
                        props_strs.push(format!("get {key}() {{ return {e_str}; }}"));
                    }
                }
                None => {
                    props_strs.push(format!("{key}: true"));
                }
            }
        }

        let props_arg = if props_strs.is_empty() {
            "null".to_string()
        } else {
            format!("{{ {} }}", props_strs.join(", "))
        };

        let mut children_args = Vec::new();
        for child in &elem.children {
            match child {
                JsxChild::Element(child_elem) => {
                    children_args.push(self.emit_jsx_element(child_elem));
                }
                JsxChild::Fragment(child_frag) => {
                    children_args.push(self.emit_jsx_fragment(child_frag));
                }
                JsxChild::Text(text) => {
                    let formatted = if text.ends_with(':') {
                        format!("{text} ")
                    } else {
                        text.clone()
                    };
                    children_args.push(
                        serde_json::to_string(&formatted)
                            .unwrap_or_else(|_| format!("\"{formatted}\"")),
                    );
                }
                JsxChild::Expr(expr) => {
                    if self.expr_reads_any_signal(expr)
                        && !matches!(expr.kind, ExprKind::ArrowFn { .. })
                    {
                        let inner = self.emit_expr_to_string(expr);
                        children_args.push(format!("() => ({inner})"));
                        continue;
                    }
                    children_args.push(self.emit_expr_to_string(expr));
                }
            }
        }

        if children_args.is_empty() {
            format!("h({tag}, {props_arg})")
        } else {
            format!("h({tag}, {props_arg}, {})", children_args.join(", "))
        }
    }

    fn emit_jsx_fragment(&mut self, frag: &JsxFragment) -> String {
        let mut children_args = Vec::new();
        for child in &frag.children {
            match child {
                JsxChild::Element(child_elem) => {
                    children_args.push(self.emit_jsx_element(child_elem));
                }
                JsxChild::Fragment(child_frag) => {
                    children_args.push(self.emit_jsx_fragment(child_frag));
                }
                JsxChild::Text(text) => {
                    let formatted = if text.ends_with(':') {
                        format!("{text} ")
                    } else {
                        text.clone()
                    };
                    children_args.push(
                        serde_json::to_string(&formatted)
                            .unwrap_or_else(|_| format!("\"{formatted}\"")),
                    );
                }
                JsxChild::Expr(expr) => {
                    if self.expr_reads_any_signal(expr)
                        && !matches!(expr.kind, ExprKind::ArrowFn { .. })
                    {
                        let inner = self.emit_expr_to_string(expr);
                        children_args.push(format!("() => ({inner})"));
                        continue;
                    }
                    children_args.push(self.emit_expr_to_string(expr));
                }
            }
        }
        format!("h(\"\", null, {})", children_args.join(", "))
    }

    fn expr_reads_any_signal(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Ident(name) => self.signals.contains(name),
            ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
                self.expr_reads_any_signal(object)
            }
            ExprKind::IndexAccess { object, index } => {
                self.expr_reads_any_signal(object) || self.expr_reads_any_signal(index)
            }
            ExprKind::BinOp { left, right, .. } => {
                self.expr_reads_any_signal(left) || self.expr_reads_any_signal(right)
            }
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.expr_reads_any_signal(cond)
                    || self.expr_reads_any_signal(then_expr)
                    || self.expr_reads_any_signal(else_expr)
            }
            ExprKind::FnCall { args, .. } => args.iter().any(|a| self.expr_reads_any_signal(a)),
            ExprKind::CallValue { callee, args, .. } => {
                self.expr_reads_any_signal(callee)
                    || args.iter().any(|a| self.expr_reads_any_signal(a))
            }
            ExprKind::Not(inner) | ExprKind::Neg(inner) => self.expr_reads_any_signal(inner),
            _ => false,
        }
    }
}

fn discover_component_styles(src_dir: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if src_dir.is_dir() {
        collect_css_recursive(src_dir, &mut map);
    }
    map
}

fn collect_css_recursive(dir: &Path, map: &mut HashMap<String, String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_css_recursive(&path, map);
        } else if path.extension().and_then(|s| s.to_str()) == Some("css") {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if stem == "style" || stem == "app" || stem.is_empty() {
                continue;
            }
            let tyr_sibling = path.with_extension("tyr");
            if tyr_sibling.is_file() {
                if let Ok(raw_css) = std::fs::read_to_string(&path) {
                    let scoped = scope_component_css(&raw_css, stem);
                    map.insert(stem.to_string(), scoped);
                }
            }
        }
    }
}

fn scope_component_css(raw_css: &str, component_name: &str) -> String {
    let mut result = String::new();
    let mut chars = raw_css.chars().peekable();
    let prefix = format!("[data-tyr=\"{component_name}\"]");

    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            result.push(chars.next().unwrap());
            continue;
        }

        if c == '/' {
            chars.next();
            if chars.peek() == Some(&'*') {
                chars.next();
                result.push_str("/*");
                while let Some(ch) = chars.next() {
                    result.push(ch);
                    if ch == '*' && chars.peek() == Some(&'/') {
                        result.push(chars.next().unwrap());
                        break;
                    }
                }
                continue;
            } else {
                result.push('/');
                continue;
            }
        }

        if c == '@' {
            let mut at_line = String::new();
            while let Some(&ch) = chars.peek() {
                if ch == '{' {
                    break;
                }
                at_line.push(chars.next().unwrap());
            }
            let trimmed_at = at_line.trim();
            if trimmed_at.starts_with("@keyframes") || trimmed_at.starts_with("@-webkit-keyframes")
            {
                result.push_str(&at_line);
                if chars.peek() == Some(&'{') {
                    result.push(chars.next().unwrap());
                    let mut depth = 1;
                    while let Some(ch) = chars.next() {
                        result.push(ch);
                        if ch == '{' {
                            depth += 1;
                        } else if ch == '}' {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                    }
                }
                continue;
            } else if trimmed_at.starts_with("@media") || trimmed_at.starts_with("@supports") {
                result.push_str(&at_line);
                if chars.peek() == Some(&'{') {
                    chars.next();
                    result.push_str(" {\n");
                    let mut inner_css = String::new();
                    let mut depth = 1;
                    while let Some(ch) = chars.next() {
                        if ch == '{' {
                            depth += 1;
                            inner_css.push(ch);
                        } else if ch == '}' {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            } else {
                                inner_css.push(ch);
                            }
                        } else {
                            inner_css.push(ch);
                        }
                    }
                    result.push_str(&scope_component_css(&inner_css, component_name));
                    result.push_str("\n}\n");
                }
                continue;
            } else {
                result.push_str(&at_line);
                continue;
            }
        }

        let mut selector = String::new();
        while let Some(&ch) = chars.peek() {
            if ch == '{' {
                break;
            }
            selector.push(chars.next().unwrap());
        }

        let trimmed_sel = selector.trim();
        if trimmed_sel.is_empty() {
            if chars.peek() == Some(&'{') {
                result.push(chars.next().unwrap());
            }
            continue;
        }

        let scoped_selectors: Vec<String> = trimmed_sel
            .split(',')
            .map(|s| {
                let s = s.trim();
                if s.is_empty() {
                    return String::new();
                }
                if s.starts_with(':') {
                    format!("{prefix}{s}")
                } else {
                    format!("{prefix} {s}, {prefix}{s}")
                }
            })
            .filter(|s| !s.is_empty())
            .collect();

        result.push_str(&scoped_selectors.join(", "));
        result.push(' ');

        if chars.peek() == Some(&'{') {
            result.push(chars.next().unwrap());
            let mut depth = 1;
            while let Some(ch) = chars.next() {
                result.push(ch);
                if ch == '{' {
                    depth += 1;
                } else if ch == '}' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
        }
    }

    result
}

#[cfg(test)]
mod reactive_runtime_tests {
    use super::{
        WEB_RUNTIME_PREAMBLE, WebEmitter, emit_env_literal, emit_module_graph_manifest,
        emit_module_graph_manifest_with_chunks, emit_web_bundle, emit_web_bundle_with_devtools,
        web_chunk_file_name, web_contains_identifier, web_runtime_preamble_with_devtools,
    };
    use std::collections::HashMap;
    use std::io::Write;
    use std::process::{Command, Stdio};
    use tyrus_core::ast::{Expr, ExprKind};
    use tyrus_core::span::Span;

    #[test]
    fn non_instrumented_emitters_skip_source_mapping_work() {
        let mut emitter = WebEmitter::new(
            HashMap::new(),
            String::new(),
            HashMap::new(),
            std::path::Path::new("/source-map-test-does-not-exist"),
        );
        emitter.current_source_path = Some("src/main.tyr".to_string());
        emitter.record_source_mapping(Span { start: 0, end: 1 });
        assert!(emitter.source_mappings.is_empty());
    }

    #[test]
    fn every_public_web_function_has_a_runtime_dispatch_and_signature() {
        let runtime_exports = super::web_runtime_export_names()
            .into_iter()
            .collect::<std::collections::HashSet<_>>();
        for name in tyrus_core::module_loader::native_export_names("tyrus:web") {
            if matches!(
                name.as_str(),
                "createElement" | "createText" | "createFragment"
            ) {
                continue;
            }
            let info = tyrus_core::module_loader::native_export_analysis_info("tyrus:web", &name)
                .expect("listed web export has analysis metadata");
            if !matches!(
                info.ty,
                tyrus_core::ast::Type::Function { .. }
                    | tyrus_core::ast::Type::GenericFunction { .. }
            ) {
                continue;
            }
            let target = tyrus_core::module_loader::native_export_target("tyrus:web", &name)
                .expect("callable web export has a runtime target");
            assert!(
                runtime_exports.contains(&target),
                "`{name}` targets `{target}`, which is not exported by the web runtime"
            );
            assert_ne!(
                info.ty,
                tyrus_core::ast::Type::Unknown,
                "`{name}` must publish a typed callable signature"
            );
        }
    }

    #[test]
    fn web_utility_exports_follow_url_dom_formatting_and_crypto_contracts() {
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
            r##"const styleValues = new Map();
const target = {{
  style: {{ setProperty(name, value) {{ styleValues.set(name, value); }} }},
  insertAdjacentHTML(position, html) {{ this.inserted = [position, html]; }},
  remove() {{ this.removed = true; }},
  requestPointerLock() {{ document.pointerLockElement = this; return Promise.resolve(); }},
  scrollIntoView(options) {{ this.scrollOptions = options; }}
}};
globalThis.document = {{
  pointerLockElement: null,
  querySelector(selector) {{ return selector === "#target" ? target : null; }},
  exitPointerLock() {{ this.pointerLockElement = null; }}
}};
globalThis.window = {{
  location: {{ href: "https://example.test/" }},
  devicePixelRatio: 2,
  getComputedStyle() {{ return {{ getPropertyValue(name) {{ return styleValues.get(name) || ""; }} }}; }}
}};
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: {{ maxTouchPoints: 2, getGamepads() {{ return [{{}}, null, {{}}]; }} }} }});
Object.defineProperty(globalThis, "CSS", {{ configurable: true, value: {{ supports(query) {{ return query === "selector(.card > .title)"; }} }} }});
{WEB_RUNTIME_PREAMBLE}
const digest = await cryptoDigest("SHA-256", "abc");
const compressedText = await compressString("compression round trip ✓", "gzip");
const decompressedText = await decompressString(compressedText, "gzip");
const routeMatch = JSON.parse(matchRoute("/users/:id", "/users/a%2Fb"));
const result = {{
  url: buildUrl("/items?old=1", '{{"q":"a b","old":"2"}}'),
  invalidUrlInput: buildUrl("/items", "not-json"),
  routeMatch,
  routeMismatch: matchRoute("/users/:id", "/posts/1"),
  malformedRouteEscape: matchRoute("/users/:id", "/users/%E0%A4%A"),
  formattedNumber: formatNumber(1234.5, "en-US", ""),
  formattedCurrency: formatNumber(1234.5, "en-US", "USD"),
  relativeTime: formatRelativeTime(-1, "day", "en-US"),
  formattedDateExists: formatDateTime(0, "en-US", "short").length > 0,
  digest,
  compressionRoundTrip: decompressedText,
  invalidCompressedData: await decompressString("not-base64", "gzip"),
  unsupportedCompressionFormat: await compressString("data", "unsupported"),
  randomBytesLength: cryptoRandomBytes(4).length,
  unicodeBase64: base64Encode("Tyrus ✓"),
  unicodeBase64RoundTrip: base64Decode(base64Encode("Tyrus ✓")),
  invalidBase64: base64Decode("%%%"),
  singlePassEntityDecode: unescapeHtml("&amp;lt;"),
  truncateWithShortLimit: truncate("hello", 2),
  truncateWithLongSuffix: truncate("hello", 2, "***"),
  truncateWithZeroLimit: truncate("hello", 0),
  accentedSlug: slugify("Crème brûlée - São_Paulo!"),
  malformedHex: [hexToRgb("12gg34"), isDarkColor("12gg34"), adjustBrightness("12gg34", 20)]
}};
setElementStyle("#target", "color", "rebeccapurple");
result.styleValue = getElementStyle("#target", "color");
setElementStyles("#target", '{{"display":"grid","gap":"8px"}}');
result.styleMapValues = [getElementStyle("#target", "display"), getElementStyle("#target", "gap")];
insertHtml("#target", "beforeend", "<span>safe fixture</span>");
result.insertedHtml = target.inserted;
result.devicePixelRatio = getDevicePixelRatio();
result.touchDevice = isTouchDevice();
result.gamepadCount = getGamepadCount();
result.selectorSupported = supportsCssSelector(".card > .title");
result.encodedUri = encodeUriComponent("a b/");
result.decodedUri = decodeUriComponent("a%20b");
result.invalidDecodedUri = decodeUriComponent("%E0%A4%A");
const pointerLockGranted = await requestPointerLock("#target");
result.pointerLockGranted = pointerLockGranted && isPointerLocked();
exitPointerLock();
result.pointerLockReleased = !isPointerLocked();
scrollToElement("#target", "instant");
result.scrollBehavior = target.scrollOptions.behavior;
performanceMark("tyrus-web-conformance-start");
performanceMark("tyrus-web-conformance-end");
result.performanceMeasureWorks = performanceMeasure("tyrus-web-conformance-measure", "tyrus-web-conformance-start", "tyrus-web-conformance-end") >= 0;
clearPerformanceMarks("tyrus-web-conformance-start");
clearPerformanceMarks("tyrus-web-conformance-end");
clearPerformanceMeasures("tyrus-web-conformance-measure");
removeElement("#target");
result.removed = target.removed;
console.log(JSON.stringify(result));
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
            r##"{"url":"/items?old=2&q=a+b","invalidUrlInput":"/items","routeMatch":{"id":"a/b"},"routeMismatch":null,"malformedRouteEscape":null,"formattedNumber":"1,234.5","formattedCurrency":"$1,234.50","relativeTime":"yesterday","formattedDateExists":true,"digest":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad","compressionRoundTrip":"compression round trip ✓","invalidCompressedData":"","unsupportedCompressionFormat":"","randomBytesLength":8,"unicodeBase64":"VHlydXMg4pyT","unicodeBase64RoundTrip":"Tyrus ✓","invalidBase64":"","singlePassEntityDecode":"&lt;","truncateWithShortLimit":"..","truncateWithLongSuffix":"**","truncateWithZeroLimit":"","accentedSlug":"creme-brulee-sao-paulo","malformedHex":["rgb(0, 0, 0)",false,"#000000"],"styleValue":"rebeccapurple","styleMapValues":["grid","8px"],"insertedHtml":["beforeend","<span>safe fixture</span>"],"devicePixelRatio":2,"touchDevice":true,"gamepadCount":2,"selectorSupported":true,"encodedUri":"a%20b%2F","decodedUri":"a b","invalidDecodedUri":"%E0%A4%A","pointerLockGranted":true,"pointerLockReleased":true,"scrollBehavior":"instant","performanceMeasureWorks":true,"removed":true}"##
        );
    }

    #[test]
    fn dom_element_helpers_update_classes_attributes_text_styles_and_geometry() {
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
const attributes = new Map();
const styles = new Map();
const target = {{
  classList: {{ add(name) {{ classes.add(name); }}, remove(name) {{ classes.delete(name); }}, contains(name) {{ return classes.has(name); }}, toggle(name) {{ if (classes.has(name)) {{ classes.delete(name); return false; }} classes.add(name); return true; }} }},
  style: {{ setProperty(name, value) {{ styles.set(name, value); }}, getPropertyValue(name) {{ return styles.get(name) || ""; }} }},
  textContent: "before",
  value: "old",
  scrollLeft: 2,
  scrollTop: 3,
  getAttribute(name) {{ return attributes.has(name) ? attributes.get(name) : null; }},
  setAttribute(name, value) {{ attributes.set(name, value); }},
  removeAttribute(name) {{ attributes.delete(name); }},
  hasAttribute(name) {{ return attributes.has(name); }},
  getBoundingClientRect() {{ return {{ x: 10, y: 20, width: 30, height: 40, top: 20, right: 40, bottom: 60, left: 10 }}; }},
  scrollTo(options) {{ this.scrollLeft = options.left; this.scrollTop = options.top; this.scrollOptions = options; }}
}};
const rootStyles = new Map();
globalThis.document = {{
  documentElement: {{ style: {{ setProperty(name, value) {{ rootStyles.set(name, value); }} }} }},
  body: target,
  querySelector(selector) {{ return selector === "#target" ? target : null; }}
}};
globalThis.window = {{ location: {{ href: "https://example.test/", pathname: "/", hash: "" }}, getComputedStyle(element) {{ const map = element === document.documentElement ? rootStyles : styles; return {{ getPropertyValue(name) {{ return map.get(name) || ""; }} }}; }}, scrollTo(x, y) {{ this.scrollPosition = [x, y]; }}, scrollBy(x, y) {{ this.scrollDelta = [x, y]; }} }};
{WEB_RUNTIME_PREAMBLE}
setElementAttribute("#target", "data-state", "ready");
const attributeBeforeRemoval = getElementAttribute("#target", "data-state");
const hasAttributeBeforeRemoval = hasElementAttribute("#target", "data-state");
removeElementAttribute("#target", "data-state");
addClass("#target", "active");
const hasClassAfterAdd = hasClass("#target", "active");
const toggledOff = toggleClass("#target", "active");
const toggledOn = toggleClass("#target", "active");
removeClass("#target", "active");
setElementText("#target", "updated");
setElementValue("#target", "typed");
setCssVariable("accent", "rebeccapurple");
setDocumentCssVariable("accent", "tomato");
setDocumentCssVariable("accent", "teal", "#target");
setElementScroll("#target", 12, 34, "instant");
scrollTo(5, 6);
scrollBy(7, 8);
const result = {{
  attributeBeforeRemoval,
  hasAttributeBeforeRemoval,
  attributeRemoved: !hasElementAttribute("#target", "data-state"),
  hasClassAfterAdd,
  toggledOff,
  toggledOn,
  classRemoved: !hasClass("#target", "active"),
  text: getElementText("#target"),
  value: getElementValue("#target"),
  rootCss: getCssVariable("accent"),
  targetCss: styles.get("--accent"),
  rect: getElementRect("#target"),
  measuredRect: JSON.parse(measureElement("#target")),
  scroll: JSON.parse(getElementScroll("#target")),
  scrollBehavior: target.scrollOptions.behavior,
  windowScroll: window.scrollPosition,
  windowScrollDelta: window.scrollDelta
}};
globalThis.document = undefined;
result.noDomText = getElementText("#target");
result.noDomClass = hasClass("#target", "active");
result.noDomMeasurement = measureElement("#target");
console.log(JSON.stringify(result));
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
            r##"{"attributeBeforeRemoval":"ready","hasAttributeBeforeRemoval":true,"attributeRemoved":true,"hasClassAfterAdd":true,"toggledOff":false,"toggledOn":true,"classRemoved":true,"text":"updated","value":"typed","rootCss":"tomato","targetCss":"teal","rect":{"x":10,"y":20,"width":30,"height":40,"top":20,"right":40,"bottom":60,"left":10},"measuredRect":{"x":10,"y":20,"width":30,"height":40,"top":20,"right":40,"bottom":60,"left":10},"scroll":{"x":12,"y":34},"scrollBehavior":"instant","windowScroll":[5,6],"windowScrollDelta":[7,8],"noDomText":"","noDomClass":false,"noDomMeasurement":"{}"}"##
        );
    }

    #[test]
    fn image_and_canvas_helpers_scale_encode_and_fallback_on_tainted_resources() {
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
            r##"const draws = [];
const canvases = [];
let failPixelRead = false;
const canvasElement = {{ toDataURL(type) {{ if (type === "image/tainted") throw new Error("tainted"); return "existing-canvas:" + type; }} }};
const video = {{ videoWidth: 640, videoHeight: 480 }};
const capture = {{ getBoundingClientRect() {{ return {{ width: 120.6, height: 80.4 }}; }}, cloneNode() {{ return {{ tagName: "DIV" }}; }} }};
class CanvasFixture {{
  constructor() {{ this.width = 0; this.height = 0; this.ctx = {{ font: "", measureText(text) {{ return {{ width: text.length * 12 }}; }}, drawImage(...args) {{ draws.push(args.map((value) => value && value.src ? value.src : value && value.tagName ? value.tagName : value)); }}, getImageData() {{ if (failPixelRead) throw new Error("tainted pixels"); const data = new Uint8ClampedArray(400); for (let i = 0; i < data.length; i += 4) {{ data[i] = 100; data[i + 1] = 150; data[i + 2] = 200; data[i + 3] = 255; }} return {{ data }}; }} }}; }}
  getContext(type) {{ return type === "2d" ? this.ctx : null; }}
  toDataURL(type, quality) {{ return `${{type}}:${{this.width}}x${{this.height}}:${{quality == null ? "default" : quality}}`; }}
}}
class ImageFixture {{ constructor() {{ this.width = 400; this.height = 200; }} set src(value) {{ this._src = value; if (String(value).startsWith("error:")) this.onerror(); else this.onload(); }} get src() {{ return this._src; }} }}
globalThis.Image = ImageFixture;
globalThis.XMLSerializer = class {{ serializeToString(node) {{ return `<${{node.tagName.toLowerCase()}}>captured</${{node.tagName.toLowerCase()}}>`; }} }};
globalThis.document = {{ querySelector(selector) {{ return {{ "#canvas": canvasElement, "#video": video, "#capture": capture }}[selector] || null; }}, createElement(tag) {{ if (tag === "canvas") {{ const canvas = new CanvasFixture(); canvases.push(canvas); return canvas; }} return {{}}; }} }};
globalThis.window = {{ location: {{ href: "https://example.test/", pathname: "/", hash: "" }} }};
{WEB_RUNTIME_PREAMBLE}
const measuredText = measureText("abcd", "12px serif");
const canvasData = canvasToDataUrl("#canvas", "image/webp");
const taintedCanvas = canvasToDataUrl("#canvas", "image/tainted");
const photo = takePhoto("#video");
const resized = await resizeImage("image:source", 200, 100, 1.5);
const invalidResize = await resizeImage("image:source", 0, 100, 0.8);
const failedResize = await resizeImage("error:resize", 200, 100, 0.8);
const cropped = await cropImage("image:source", 10, 20, 50, 40);
const invalidCrop = await cropImage("image:source", 0, 0, -1, 10);
const failedCrop = await cropImage("error:crop", 0, 0, 10, 10);
const dominant = await extractDominantColor("image:source");
failPixelRead = true;
const taintedDominant = await extractDominantColor("image:tainted");
failPixelRead = false;
const screenshot = await captureElementScreenshot("#capture");
const missingScreenshot = await captureElementScreenshot("#missing");
const resizeDraw = draws.find((args) => args.length === 5 && args[0] === "image:source");
const cropDraw = draws.find((args) => args.length === 9 && args[0] === "image:source");
globalThis.document = undefined;
const missingCanvas = canvasToDataUrl("#canvas", "image/png");
const fallbackMeasure = measureText("abcd", "12px serif");
const missingImage = await resizeImage("unchanged", 20, 20, 0.5);
console.log(JSON.stringify({{ measuredText, canvasData, taintedCanvas, photo, resized, invalidResize, failedResize, cropped, invalidCrop, failedCrop, dominant, taintedDominant, screenshot, missingScreenshot, resizeDraw, cropDraw, canvasCount: canvases.length, missingCanvas, fallbackMeasure, missingImage }}));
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
            r##"{"measuredText":48,"canvasData":"existing-canvas:image/webp","taintedCanvas":"","photo":"image/png:640x480:default","resized":"image/jpeg:200x100:1","invalidResize":"image:source","failedResize":"error:resize","cropped":"image/png:50x40:default","invalidCrop":"image:source","failedCrop":"error:crop","dominant":"#6496c8","taintedDominant":"#000000","screenshot":"image/png:121x80:default","missingScreenshot":"","resizeDraw":["image:source",0,0,200,100],"cropDraw":["image:source",10,20,50,40,0,0,50,40],"canvasCount":7,"missingCanvas":"","fallbackMeasure":32,"missingImage":"unchanged"}"##
        );
    }

    #[test]
    fn uri_metrics_geo_color_and_document_helpers_follow_edge_case_contracts() {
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
            r##"const metas = new Map();
const headNodes = [];
let favicon;
const head = {{ appendChild(node) {{ headNodes.push(node); if (node.tagName === "meta") metas.set(node.name, node); if (node.tagName === "link") favicon = node; }} }};
globalThis.document = {{ title: "", referrer: "https://origin.example/page", head, querySelector(selector) {{ if (selector.startsWith("meta[name=\"")) return metas.get(selector.slice(11, -2)) || null; if (selector.startsWith("link[rel")) return favicon || null; return null; }}, createElement(tag) {{ const attrs = new Map(); return {{ tagName: tag, setAttribute(name, value) {{ attrs.set(name, value); if (name === "name") this.name = value; if (name === "content") this.content = value; }}, getAttribute(name) {{ return attrs.get(name); }} }}; }}, getElementsByTagName(name) {{ return name === "head" ? [head] : []; }} }};
globalThis.window = {{ location: {{ href: "https://example.test/", pathname: "/", hash: "" }}, setTimeout(callback, delay) {{ return globalThis.setTimeout(callback, delay); }}, clearTimeout(id) {{ globalThis.clearTimeout(id); }}, CSS: {{ supports(property, value) {{ return property === "display" && value === "grid"; }} }} }};
{WEB_RUNTIME_PREAMBLE}
setTitle("Tyrus Page");
setMeta("description", "first");
setMeta("description", "updated description");
setDocumentFavicon("/favicon.svg");
const uriEncoded = encodeUri("a b/✓");
const uriDecoded = decodeUri(uriEncoded);
const invalidUriDecoded = decodeUri("%E0%A4%A");
const escapedHtml = escapeHtml("<a x='1'>&\"</a>");
const strippedHtml = stripHtml("<b>safe</b><script>bad</script>");
const metrics = JSON.parse(computeMetrics("[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,1e400]"));
const invalidMetrics = computeMetrics("not-json");
const emptyMetrics = computeMetrics("[]");
const distance = calculateGeoDistance(0, 0, 0, 1);
const samePointDistance = calculateGeoDistance(37.5, -122.25, 37.5, -122.25);
const rgb = rgbToHex(300, -10, 15.6);
const cssSupported = supportsCss("display", "grid");
const cssUnsupported = supportsCss("display", "invalid");
const performanceValue = performanceNow();
await sleep(0);
const result = {{ title: document.title, metaContent: metas.get("description").content, metaCount: metas.size, faviconHref: favicon.href, uriEncoded, uriDecoded, invalidUriDecoded, escapedHtml, strippedHtml, metrics, invalidMetrics, emptyMetrics, distance, samePointDistance, rgb, cssSupported, cssUnsupported, referrer: getReferrer(), performanceNonNegative: performanceValue >= 0 }};
globalThis.document = undefined;
result.noDomReferrer = getReferrer();
setTitle("ignored");
setMeta("description", "ignored");
setDocumentFavicon("/ignored.ico");
console.log(JSON.stringify(result));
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
            r##"{"title":"Tyrus Page","metaContent":"updated description","metaCount":1,"faviconHref":"/favicon.svg","uriEncoded":"a%20b%2F%E2%9C%93","uriDecoded":"a b/✓","invalidUriDecoded":"%E0%A4%A","escapedHtml":"&lt;a x=&#039;1&#039;&gt;&amp;&quot;&lt;/a&gt;","strippedHtml":"safebad","metrics":{"count":20,"min":1,"max":20,"mean":10.5,"stdDev":5.77,"median":10.5,"p95":19,"p99":20},"invalidMetrics":"{}","emptyMetrics":"{}","distance":111194.93,"samePointDistance":0,"rgb":"#ff0010","cssSupported":true,"cssUnsupported":false,"referrer":"https://origin.example/page","performanceNonNegative":true,"noDomReferrer":""}"##
        );
    }

    #[test]
    fn browser_clipboard_sharing_notification_badge_vibration_and_wake_lock_follow_permissions() {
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
            r##"const clipboardWrites = [];
const notificationInstances = [];
const badgeCalls = [];
const vibrations = [];
const wake = {{ requests: 0, releases: 0 }};
let clipboardText = "clipboard value";
const clipboard = {{ async writeText(value) {{ clipboardWrites.push(value); }}, async readText() {{ return clipboardText; }}, async write(items) {{ this.items = items; }} }};
const browserNavigator = {{ clipboard, shareCalls: [], share(payload) {{ this.shareCalls.push(payload); return Promise.resolve(); }}, canShare(payload) {{ this.canSharePayload = payload; return true; }}, setAppBadge(value) {{ badgeCalls.push(["set", value]); return Promise.resolve(); }}, clearAppBadge() {{ badgeCalls.push(["clear"]); return Promise.resolve(); }}, vibrate(value) {{ vibrations.push(value); return true; }}, wakeLock: {{ async request() {{ wake.requests++; return {{ async release() {{ wake.releases++; }} }}; }} }} }};
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: browserNavigator }});
class ClipboardItemFixture {{ constructor(values) {{ this.values = values; }} }}
globalThis.ClipboardItem = ClipboardItemFixture;
class NotificationFixture {{ static permission = "granted"; static async requestPermission() {{ return this.permission; }} constructor(title, options) {{ notificationInstances.push([title, options]); }} }}
globalThis.Notification = NotificationFixture;
globalThis.window = {{ location: {{ href: "https://example.test/", pathname: "/", hash: "" }} }};
{WEB_RUNTIME_PREAMBLE}
await clipboardWriteText("write me");
const clipboardRead = await clipboardReadText();
const copied = await copyToClipboard("copy me");
const copiedBlob = await clipboardWriteBlob("payload", "text/plain");
const readCopy = await readFromClipboard();
const shareAvailable = canShare();
await share("title", "message", "https://example.test/share");
const permission = await requestNotificationPermission();
showNotification("Notice", "Body");
const notificationCount = notificationInstances.length;
await setAppBadge(4);
await clearAppBadge();
const vibrateResult = vibrate(25);
const patternResult = vibrateDevicePattern("10,invalid,20");
const wakeRequested = await requestWakeLock();
await releaseWakeLock();
const screenAwake = await keepScreenAwake(true);
const screenReleased = await keepScreenAwake(false);
clipboard.writeText = () => Promise.reject(new Error("denied"));
clipboard.readText = () => Promise.reject(new Error("denied"));
const deniedCopy = await copyToClipboard("denied");
const deniedRead = await readFromClipboard();
let directWriteRejected = false;
try {{ await clipboardWriteText("denied"); }} catch (error) {{ directWriteRejected = true; }}
NotificationFixture.permission = "denied";
showNotification("Hidden", "Denied permission");
const deniedNotificationCount = notificationInstances.length;
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: {{}} }});
Object.defineProperty(globalThis, "Notification", {{ configurable: true, value: undefined }});
const unsupported = {{ share: canShare(), copy: await copyToClipboard("x"), read: await readFromClipboard(), blob: await clipboardWriteBlob("x", "text/plain"), vibrate: vibrate(1), pattern: vibrateDevicePattern("1"), wake: await requestWakeLock(), awake: await keepScreenAwake(true), notificationPermission: await requestNotificationPermission() }};
console.log(JSON.stringify({{ clipboardWrites, clipboardRead, copied, copiedBlob, readCopy, blobWriteCount: clipboard.items.length, shareAvailable, sharePayload: browserNavigator.shareCalls[0], canSharePayload: browserNavigator.canSharePayload, permission, notificationCount, deniedNotificationCount, badgeCalls, vibrateResult, patternResult, vibrations, wakeRequested, wakeRequests: wake.requests, wakeReleases: wake.releases, screenAwake, screenReleased, deniedCopy, deniedRead, directWriteRejected, unsupported }}));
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
            r##"{"clipboardWrites":["write me","copy me"],"clipboardRead":"clipboard value","copied":true,"copiedBlob":true,"readCopy":"clipboard value","blobWriteCount":1,"shareAvailable":true,"sharePayload":{"title":"title","text":"message","url":"https://example.test/share"},"canSharePayload":{"text":"test"},"permission":"granted","notificationCount":1,"deniedNotificationCount":1,"badgeCalls":[["set",4],["clear"]],"vibrateResult":true,"patternResult":true,"vibrations":[25,[10,20]],"wakeRequested":true,"wakeRequests":2,"wakeReleases":2,"screenAwake":true,"screenReleased":false,"deniedCopy":false,"deniedRead":"","directWriteRejected":true,"unsupported":{"share":false,"copy":false,"read":"","blob":false,"vibrate":false,"pattern":false,"wake":false,"awake":false,"notificationPermission":"denied"}}"##
        );
    }

    #[test]
    fn browser_navigation_page_controls_and_fullscreen_follow_mocked_state() {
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
            r##"const calls = [];
const target = {{ focus() {{ calls.push("focus"); }}, blur() {{ calls.push("blur"); }} }};
globalThis.document = {{ fullscreenElement: null, querySelector(selector) {{ return selector === "#field" ? target : null; }}, documentElement: {{ async requestFullscreen() {{ document.fullscreenElement = this; calls.push("enterFullscreen"); }} }}, async exitFullscreen() {{ document.fullscreenElement = null; calls.push("exitFullscreen"); }} }};
globalThis.window = {{
  location: {{ href: "https://example.test/start?old=1#before", search: "?old=1", hash: "#before", reload() {{ calls.push("reload"); }} }},
  history: {{ back() {{ calls.push("back"); }}, forward() {{ calls.push("forward"); }}, go(delta) {{ calls.push(["go", delta]); }}, replaceState(state, title, url) {{ calls.push(["replace", title]); const parsed = new URL(url); window.location.href = parsed.toString(); window.location.search = parsed.search; }} }},
  print() {{ calls.push("print"); }}
}};
{WEB_RUNTIME_PREAMBLE}
historyBack();
historyForward();
historyGo(2.9);
reloadPage();
focus("#field");
blur("#field");
printPage();
const currentSearch = getSearchParam("old");
setSearchParam("q", "a b");
const updatedSearch = getSearchParam("q");
const updatedHref = window.location.href;
setHash("#after");
const updatedHash = getHash();
const initiallyFullscreen = isFullscreen();
await requestFullscreen();
const fullscreenAfterRequest = isFullscreen();
await exitFullscreen();
const fullscreenAfterExit = isFullscreen();
globalThis.document = undefined;
globalThis.window = undefined;
await requestFullscreen();
await exitFullscreen();
const unsupportedFullscreen = isFullscreen();
historyBack();
focus("#field");
printPage();
console.log(JSON.stringify({{ calls, currentSearch, updatedSearch, updatedHref, updatedHash, initiallyFullscreen, fullscreenAfterRequest, fullscreenAfterExit, unsupportedFullscreen }}));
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
            r##"{"calls":["back","forward",["go",2],"reload","focus","blur","print",["replace",""],"enterFullscreen","exitFullscreen"],"currentSearch":"1","updatedSearch":"a b","updatedHref":"https://example.test/start?old=1&q=a+b#before","updatedHash":"#after","initiallyFullscreen":false,"fullscreenAfterRequest":true,"fullscreenAfterExit":false,"unsupportedFullscreen":false}"##
        );
    }

    #[test]
    fn permissions_service_workers_battery_and_beacon_resolve_errors_to_contract_fallbacks() {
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
            r##"const calls = [];
let failPermission = false;
let failRegistration = false;
let failUnregistration = false;
let beaconMode = "sent";
const registration = {{ async unregister() {{ calls.push("unregister"); return true; }} }};
const browserNavigator = {{
  serviceWorker: {{ async register(url) {{ calls.push(["register", url]); if (failRegistration) throw new Error("registration failed"); return registration; }}, async getRegistration() {{ if (failUnregistration) throw new Error("lookup failed"); return registration; }} }},
  permissions: {{ async query(options) {{ calls.push(["permission", options.name]); if (failPermission) throw new Error("permission query failed"); return {{ state: "prompt" }}; }} }},
  async getBattery() {{ return {{ level: 0.4, charging: false, chargingTime: 120, dischargingTime: 0 }}; }},
  sendBeacon(url, payload) {{ calls.push(["beacon", url, payload]); if (beaconMode === "throw") throw new Error("beacon rejected"); return beaconMode === "sent"; }}
}};
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: browserNavigator }});
globalThis.window = {{ location: {{ href: "https://example.test/", pathname: "/", hash: "" }} }};
{WEB_RUNTIME_PREAMBLE}
const registered = await registerServiceWorker("/sw.js");
const unregistered = await unregisterServiceWorker();
const permission = await queryPermission("geolocation");
const battery = await getBattery();
const batteryStatus = JSON.parse(await getBatteryStatus());
const beaconSent = sendBeaconData("/metrics", "ready");
beaconMode = "full";
const beaconFull = sendBeaconData("/metrics", "busy");
beaconMode = "throw";
const beaconThrow = sendBeaconData("/metrics", "invalid");
failPermission = true;
const deniedPermission = await queryPermission("camera");
failRegistration = true;
const failedRegistration = await registerServiceWorker("/bad-sw.js");
failUnregistration = true;
const failedUnregistration = await unregisterServiceWorker();
browserNavigator.getBattery = () => Promise.reject(new Error("battery unavailable"));
const failedBattery = await getBattery();
const failedBatteryStatus = await getBatteryStatus();
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: undefined }});
const unsupported = {{ register: await registerServiceWorker("/sw.js"), unregister: await unregisterServiceWorker(), permission: await queryPermission("camera"), battery: await getBattery(), batteryStatus: await getBatteryStatus(), beacon: sendBeaconData("/metrics", "x") }};
console.log(JSON.stringify({{ registered, unregistered, permission, battery, batteryStatus, beaconSent, beaconFull, beaconThrow, deniedPermission, failedRegistration, failedUnregistration, failedBattery, failedBatteryStatus, unsupported, calls }}));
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
            r##"{"registered":true,"unregistered":true,"permission":"prompt","battery":{"level":0.4,"charging":false,"chargingTime":120},"batteryStatus":{"charging":false,"level":0.4,"chargingTime":120,"dischargingTime":0},"beaconSent":true,"beaconFull":false,"beaconThrow":false,"deniedPermission":"denied","failedRegistration":false,"failedUnregistration":false,"failedBattery":{"level":1,"charging":true,"chargingTime":0},"failedBatteryStatus":"{}","unsupported":{"register":false,"unregister":false,"permission":"denied","battery":{"level":1,"charging":true,"chargingTime":0},"batteryStatus":"{}","beacon":false},"calls":[["register","/sw.js"],"unregister",["permission","geolocation"],["beacon","/metrics","ready"],["beacon","/metrics","busy"],["beacon","/metrics","invalid"],["permission","camera"],["register","/bad-sw.js"]]}"##
        );
    }

    #[test]
    fn audio_input_meter_reports_rms_and_releases_browser_resources() {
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
const cancelled = [];
const tracks = [{{ stopped: 0, stop() {{ this.stopped++; }} }}];
const calls = {{ disconnected: 0, closed: 0, errors: [], volumes: [] }};
let sampleValue = 0.5;
const analyser = {{ fftSize: 32, get frequencyBinCount() {{ return this.fftSize / 2; }}, getFloatTimeDomainData(buffer) {{ buffer.fill(sampleValue); }}, getByteFrequencyData(buffer) {{ buffer.fill(17); }}, disconnect() {{ calls.disconnected++; }} }};
class AudioContextFixture {{
  constructor() {{ this.state = "running"; this.destination = {{}}; }}
  createMediaStreamSource() {{ return {{ connect() {{}}, disconnect() {{ calls.disconnected++; }} }}; }}
  createAnalyser() {{ return analyser; }}
  close() {{ calls.closed++; this.state = "closed"; return Promise.resolve(); }}
}}
globalThis.window = {{ location: {{ hash: "" }}, AudioContext: AudioContextFixture, requestAnimationFrame(callback) {{ const id = nextFrame++; frames.set(id, callback); return id; }}, cancelAnimationFrame(id) {{ cancelled.push(id); frames.delete(id); }} }};
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: {{ mediaDevices: {{ getUserMedia() {{ return Promise.resolve({{ getAudioTracks() {{ return tracks; }}, getTracks() {{ return tracks; }} }}); }} }} }} }});
{WEB_RUNTIME_PREAMBLE}
const dispose = createAudioInputMeter("input", (value) => calls.volumes.push(value), (name) => calls.errors.push(name));
await Promise.resolve();
await Promise.resolve();
const frame = [...frames.values()][0];
frame();
const sampledVolume = getAudioInputVolume("input");
sampleValue = 2;
const secondFrame = [...frames.values()].at(-1);
secondFrame();
const clampedVolume = getAudioInputVolume("input");
const frequencyData = JSON.parse(getAudioFrequencyData(33));
const invalidFrequencyDataLength = JSON.parse(getAudioFrequencyData(NaN)).length;
stopAudioInputMeter("input");
dispose();
for (const callback of frames.values()) callback();
await Promise.resolve();
const afterDisposeVolume = getAudioInputVolume("input");
window.AudioContext = undefined;
const noAudioData = getAudioFrequencyData(64);
window.AudioContext = AudioContextFixture;
let rejectPermission;
globalThis.navigator.mediaDevices.getUserMedia = () => Promise.reject(Object.assign(new Error("denied"), {{ name: "NotAllowedError" }}));
createAudioInputMeter("denied", () => {{}}, (name) => calls.errors.push(name));
await Promise.resolve();
await Promise.resolve();
let resolveLate;
globalThis.navigator.mediaDevices.getUserMedia = () => new Promise((resolve) => {{ resolveLate = resolve; }});
const disposePending = createAudioInputMeter("pending", () => calls.volumes.push(99));
disposePending();
const lateTrack = {{ stopped: 0, stop() {{ this.stopped++; }} }};
resolveLate({{ getAudioTracks() {{ return [lateTrack]; }}, getTracks() {{ return [lateTrack]; }} }});
await Promise.resolve();
await Promise.resolve();
window.AudioContext = undefined;
createAudioInputMeter("unsupported", () => {{}}, (name) => calls.errors.push(name));
window.AudioContext = AudioContextFixture;
console.log(JSON.stringify({{ sampledVolume, clampedVolume, callbackVolume: calls.volumes[0], callbackCount: calls.volumes.length, frequencyData: frequencyData.slice(0, 2), invalidFrequencyDataLength, normalizedFftSize: analyser.fftSize, afterDisposeVolume, noAudioData, stoppedTracks: tracks[0].stopped, disconnectedNodes: calls.disconnected, closedContexts: calls.closed, cancelledFrames: cancelled.length, errors: calls.errors, lateTrackStops: lateTrack.stopped }}));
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
            r##"{"sampledVolume":0.5,"clampedVolume":1,"callbackVolume":0.5,"callbackCount":2,"frequencyData":[17,17],"invalidFrequencyDataLength":16,"normalizedFftSize":32,"afterDisposeVolume":0,"noAudioData":"[]","stoppedTracks":1,"disconnectedNodes":2,"closedContexts":3,"cancelledFrames":1,"errors":["NotAllowedError","NotSupportedError"],"lateTrackStops":1}"##
        );
    }

    #[test]
    fn synthesized_audio_reuses_context_and_stop_all_audio_stops_owned_sources() {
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
            r##"const stats = {{ contexts: 0, resumes: 0, starts: 0, stops: 0, analyzers: 0, paused: 0, frequencies: [], gains: [] }};
const oscillators = [];
const audioInstances = [];
class AudioContextFixture {{
  constructor() {{ stats.contexts++; this.state = "suspended"; this.currentTime = 1; this.destination = {{}}; }}
  resume() {{ stats.resumes++; this.state = "running"; return Promise.resolve(); }}
  createOscillator() {{ const oscillator = {{ type: "sine", frequency: {{ setValueAtTime(value) {{ stats.frequencies.push(value); }} }}, connect() {{}}, start() {{ stats.starts++; }}, stop() {{ stats.stops++; if (this.onended) this.onended(); }} }}; oscillators.push(oscillator); return oscillator; }}
  createGain() {{ const gain = {{ gain: {{ setValueAtTime(value) {{ stats.gains.push(value); }}, exponentialRampToValueAtTime() {{}} }}, connect() {{}} }}; return gain; }}
  createAnalyser() {{ stats.analyzers++; return {{ fftSize: 2048, frequencyBinCount: 1024, connect() {{}}, getByteFrequencyData(buffer) {{ buffer.fill(5); }} }}; }}
}}
class AudioFixture {{ constructor(src) {{ this.src = src; this.currentTime = 9; audioInstances.push(this); }} async play() {{ if (this.src.includes("blocked")) throw new Error("autoplay denied"); this.played = true; }} pause() {{ stats.paused++; this.currentTime = 0; }} }}
globalThis.Audio = AudioFixture;
globalThis.window = {{ location: {{ href: "https://example.test/", pathname: "/", hash: "" }}, AudioContext: AudioContextFixture }};
globalThis.document = {{ querySelectorAll() {{ return []; }} }};
{WEB_RUNTIME_PREAMBLE}
beep(0, 0);
createSound(330, 100, "triangle");
playTone(523, 50, "square");
const setFrequency = createAudioOscillator(220, "sawtooth");
setFrequency(330);
await playAudio("/tone.ogg");
await playAudio("/blocked.ogg");
const disposeAudioOwner = createRoot((dispose) => {{ playAudio("/owner.ogg"); return dispose; }});
disposeAudioOwner();
await Promise.resolve();
const beforeStop = {{ contexts: stats.contexts, starts: stats.starts, stops: stats.stops, analyzers: stats.analyzers, resumes: stats.resumes, frequencies: stats.frequencies.slice(), gains: stats.gains.slice(), activeOscillators: __tyrus_active_audio_oscillators.size, activeAudioElements: __tyrus_active_audio_elements.size }};
stopAllAudio();
const afterStop = {{ stops: stats.stops, paused: stats.paused, activeOscillators: __tyrus_active_audio_oscillators.size, activeAudioElements: __tyrus_active_audio_elements.size, audioCurrentTimes: audioInstances.map((audio) => audio.currentTime) }};
__tyrus_audio_ctx.state = "closed";
playTone(660, 100, "sine");
const contextRecreated = stats.contexts;
stopAllAudio();
console.log(JSON.stringify({{ beforeStop, afterStop, contextRecreated, analyzersAfterRecreate: stats.analyzers, stopsAfterRecreate: stats.stops }}));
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
            r##"{"beforeStop":{"contexts":1,"starts":4,"stops":3,"analyzers":1,"resumes":1,"frequencies":[330,523,220,330],"gains":[0.1,0.2,0.1,0.1],"activeOscillators":1,"activeAudioElements":1},"afterStop":{"stops":4,"paused":3,"activeOscillators":0,"activeAudioElements":0,"audioCurrentTimes":[0,0,0]},"contextRecreated":2,"analyzersAfterRecreate":2,"stopsAfterRecreate":5}"##
        );
    }

    #[test]
    fn browser_metadata_and_capability_exports_report_values_and_absence_fallbacks() {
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
            r##"const queries = [];
const browserWindow = {{
  location: {{ pathname: "/", hash: "" }},
  screen: {{ width: 1366, height: 768, availWidth: 1300, availHeight: 720, colorDepth: 30 }},
  innerHeight: 1000,
  visualViewport: {{ height: 500 }},
  matchMedia(query) {{
    queries.push(query);
    return {{ matches: query.includes("reduced-motion") || query.includes("single-fold-horizontal") || query.includes("dynamic-range") }};
  }},
  WebGLRenderingContext: function WebGLRenderingContext() {{}},
  indexedDB: {{}},
  AudioContext: function AudioContext() {{}},
  Notification: function Notification() {{}}
}};
const browserNavigator = {{
  onLine: true,
  connection: {{ effectiveType: "3g", type: "wifi", downlink: 6.5, rtt: 42, saveData: true }},
  userAgent: "Tyrus Browser Fixture",
  language: "pt-BR",
  languages: ["pt-BR", "en"],
  hardwareConcurrency: 8,
  deviceMemory: 16,
  maxTouchPoints: 5,
  gpu: {{}},
  serviceWorker: {{}},
  geolocation: {{}}
}};
globalThis.window = browserWindow;
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: browserNavigator }});
globalThis.document = {{
  visibilityState: "visible",
  prerendering: false,
  hasFocus() {{ return true; }},
  createElement(tag) {{ return tag === "canvas" ? {{ getContext(type) {{ return type === "webgl" ? {{}} : null; }} }} : {{}}; }}
}};
{WEB_RUNTIME_PREAMBLE}
const present = {{
  online: isOnline(), onlineConnection: isOnlineConnection(), colorScheme: prefersColorScheme(), reducedMotion: prefersReducedMotion(), screen: getScreenInfo(), network: getNetworkInfo(), userAgent: getUserAgent(), language: getLanguage(), visible: isDocumentVisible(), focused: isDocumentFocused(), cores: getHardwareConcurrency(), memory: getDeviceMemory(), effectiveType: getConnectionEffectiveType(), saveData: getConnectionSaveData(), webgl: isWebGlSupported(), webgpu: isWebGpuSupported(), wasm: isWasmSupported(), serviceWorker: isServiceWorkerSupported(), audio: isWebAudioSupported(), indexedDb: isIndexedDbSupported(), notifications: isNotificationsSupported(), geolocation: isGeolocationSupported(), networkType: getNetworkType(), prerender: isPrerender(), languages: getPreferredLanguages(), lowPower: isLowPowerMode(), foldable: isFoldableDevice(), hdr: isHdrSupported(), viewportHeight: getVisualViewportHeight(), virtualKeyboard: isVirtualKeyboardOpen(), bandwidth: getEffectiveBandwidth(), rtt: getRoundTripTime(), touch: isTouchScreenDevice()
}};
globalThis.window = {{ location: {{ hash: "" }} }};
globalThis.document = undefined;
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: undefined }});
const absent = {{
  online: isOnline(), onlineConnection: isOnlineConnection(), colorScheme: prefersColorScheme(), reducedMotion: prefersReducedMotion(), screen: getScreenInfo(), network: getNetworkInfo(), userAgent: getUserAgent(), language: getLanguage(), visible: isDocumentVisible(), focused: isDocumentFocused(), cores: getHardwareConcurrency(), memory: getDeviceMemory(), effectiveType: getConnectionEffectiveType(), saveData: getConnectionSaveData(), webgl: isWebGlSupported(), webgpu: isWebGpuSupported(), wasm: isWasmSupported(), serviceWorker: isServiceWorkerSupported(), audio: isWebAudioSupported(), indexedDb: isIndexedDbSupported(), notifications: isNotificationsSupported(), geolocation: isGeolocationSupported(), networkType: getNetworkType(), prerender: isPrerender(), languages: getPreferredLanguages(), lowPower: isLowPowerMode(), foldable: isFoldableDevice(), hdr: isHdrSupported(), viewportHeight: getVisualViewportHeight(), virtualKeyboard: isVirtualKeyboardOpen(), bandwidth: getEffectiveBandwidth(), rtt: getRoundTripTime(), touch: isTouchScreenDevice()
}};
console.log(JSON.stringify({{ present, absent, queries }}));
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
            r##"{"present":{"online":true,"onlineConnection":true,"colorScheme":"light","reducedMotion":true,"screen":{"width":1366,"height":768,"availWidth":1300,"availHeight":720,"colorDepth":30},"network":{"effectiveType":"3g","downlink":6.5,"rtt":42,"saveData":true},"userAgent":"Tyrus Browser Fixture","language":"pt-BR","visible":true,"focused":true,"cores":8,"memory":16,"effectiveType":"3g","saveData":true,"webgl":true,"webgpu":true,"wasm":true,"serviceWorker":true,"audio":true,"indexedDb":true,"notifications":true,"geolocation":true,"networkType":"wifi","prerender":false,"languages":["pt-BR","en"],"lowPower":true,"foldable":true,"hdr":true,"viewportHeight":500,"virtualKeyboard":true,"bandwidth":6.5,"rtt":42,"touch":true},"absent":{"online":false,"onlineConnection":false,"colorScheme":"light","reducedMotion":false,"screen":{"width":0,"height":0,"availWidth":0,"availHeight":0,"colorDepth":0},"network":{"effectiveType":"unknown","downlink":0,"rtt":0,"saveData":false},"userAgent":"","language":"","visible":false,"focused":false,"cores":0,"memory":0,"effectiveType":"unknown","saveData":false,"webgl":false,"webgpu":false,"wasm":true,"serviceWorker":false,"audio":false,"indexedDb":false,"notifications":false,"geolocation":false,"networkType":"unknown","prerender":false,"languages":[],"lowPower":false,"foldable":false,"hdr":false,"viewportHeight":0,"virtualKeyboard":false,"bandwidth":0,"rtt":0,"touch":false},"queries":["(prefers-color-scheme: dark)","(prefers-reduced-motion: reduce)","(prefers-reduced-motion: reduce)","(screen-spanning: single-fold-vertical)","(screen-spanning: single-fold-horizontal)","(dynamic-range: high)"]}"##
        );
    }

    #[test]
    fn indexeddb_helpers_share_one_store_close_connections_and_fallback_when_unsupported() {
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
            r##"const databases = new Map();
const openedNames = [];
let transactionCount = 0;
let closedConnections = 0;
let nextTransactionFailure = "";
function makeRequest() {{ return {{ result: undefined, error: new Error("request failed") }}; }}
function schedule(tx, request, action) {{
  queueMicrotask(() => {{
    const failure = nextTransactionFailure;
    nextTransactionFailure = "";
    if (failure === "abort") {{ tx.onabort?.(); return; }}
    try {{
      if (failure === "error") throw new Error("forced transaction error");
      const result = action();
      if (request) {{ request.result = result; request.onsuccess?.(); }}
      tx.oncomplete?.();
    }} catch (error) {{
      if (request) {{ request.error = error; request.onerror?.(); }}
      tx.onerror?.();
      tx.onabort?.();
    }}
  }});
}}
const indexedDB = {{
  open(name) {{
    openedNames.push(name);
    const request = makeRequest();
    queueMicrotask(() => {{
      let database = databases.get(name);
      const isNew = !database;
      if (!database) {{
        const stores = new Map();
        database = {{
          objectStoreNames: {{ contains(storeName) {{ return stores.has(storeName); }} }},
          createObjectStore(storeName) {{ stores.set(storeName, new Map()); }},
          transaction(storeName, mode) {{
            if (!stores.has(storeName)) throw new Error("unknown store");
            transactionCount++;
            const tx = {{
              oncomplete: null, onerror: null, onabort: null,
              objectStore() {{
                const values = stores.get(storeName);
                return {{
                  put(value, key) {{ schedule(tx, null, () => {{ values.set(key, value); }}); }},
                  get(key) {{ const req = makeRequest(); schedule(tx, req, () => values.get(key)); return req; }},
                  delete(key) {{ schedule(tx, null, () => {{ values.delete(key); }}); }},
                  clear() {{ schedule(tx, null, () => {{ values.clear(); }}); }},
                  getAllKeys() {{ const req = makeRequest(); schedule(tx, req, () => [...values.keys()]); return req; }},
                  count() {{ const req = makeRequest(); schedule(tx, req, () => values.size); return req; }}
                }};
              }}
            }};
            if (mode !== "readonly" && mode !== "readwrite") throw new Error("invalid transaction mode");
            return tx;
          }},
          close() {{ closedConnections++; }}
        }};
        databases.set(name, database);
      }}
      request.result = database;
      if (isNew) request.onupgradeneeded?.();
      request.onsuccess?.();
    }});
    return request;
  }}
}};
globalThis.window = {{ indexedDB, location: {{ href: "https://example.test/" }} }};
{WEB_RUNTIME_PREAMBLE}
const setFirst = await idbSet("first", "Ada");
const firstValue = await idbGet("first");
const missingValue = await idbGet("missing");
const keysAfterSet = await idbGetAllKeys();
const countAfterSet = await idbCount();
const deleteFirst = await idbDelete("first");
const countAfterDelete = await idbCount();
await idbSet("second", "Grace");
const clearStore = await idbClear();
const keysAfterClear = await idbGetAllKeys();
const countAfterClear = await idbCount();
nextTransactionFailure = "error";
const transactionErrorFallback = await idbSet("failed", "value");
nextTransactionFailure = "abort";
const transactionAbortFallback = await idbCount();
const sameDatabase = openedNames.every(name => name === "tyrus_storage_db");
const allConnectionsClosed = closedConnections === transactionCount;
window.indexedDB = undefined;
const unsupported = [await idbSet("x", "y"), await idbGet("x"), await idbDelete("x"), await idbClear(), await idbGetAllKeys(), await idbCount()];
console.log(JSON.stringify({{ setFirst, firstValue, missingValue, keysAfterSet, countAfterSet, deleteFirst, countAfterDelete, clearStore, keysAfterClear, countAfterClear, transactionErrorFallback, transactionAbortFallback, sameDatabase, allConnectionsClosed, unsupported }}));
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
            r##"{"setFirst":true,"firstValue":"Ada","missingValue":"","keysAfterSet":["first"],"countAfterSet":1,"deleteFirst":true,"countAfterDelete":0,"clearStore":true,"keysAfterClear":[],"countAfterClear":0,"transactionErrorFallback":false,"transactionAbortFallback":0,"sameDatabase":true,"allConnectionsClosed":true,"unsupported":[false,"",false,false,[],0]}"##
        );
    }

    #[test]
    fn configurable_indexeddb_client_closes_connections_and_handles_invalid_actions() {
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
            r##"const databases = new Map();
let openCount = 0;
let transactionCount = 0;
let closeCount = 0;
let nextFailure = "";
let failOpen = false;
const request = () => ({{ result: undefined, error: new Error("forced failure") }});
function dispatch(tx, req, action) {{
  queueMicrotask(() => {{
    const failure = nextFailure;
    nextFailure = "";
    if (failure === "abort") {{ tx.onabort?.(); return; }}
    if (failure === "error") {{ tx.onerror?.(); tx.onabort?.(); return; }}
    try {{
      const result = action();
      if (req) {{ req.result = result; req.onsuccess?.(); }}
      tx.oncomplete?.();
    }} catch (_) {{ tx.onerror?.(); tx.onabort?.(); }}
  }});
}}
const indexedDB = {{
  open(name) {{
    openCount++;
    const req = request();
    queueMicrotask(() => {{
      if (failOpen) {{ failOpen = false; req.onerror?.(); return; }}
      let database = databases.get(name);
      const isNew = !database;
      if (!database) {{
        const stores = new Map();
        database = {{
          objectStoreNames: {{ contains(storeName) {{ return stores.has(storeName); }} }},
          createObjectStore(storeName) {{ stores.set(storeName, new Map()); }},
          transaction(storeName, mode) {{
            if (!stores.has(storeName)) throw new Error("store missing");
            if (mode !== "readonly" && mode !== "readwrite") throw new Error("bad mode");
            transactionCount++;
            const tx = {{ oncomplete: null, onerror: null, onabort: null, objectStore() {{
              const values = stores.get(storeName);
              return {{
                get(key) {{ const result = request(); dispatch(tx, result, () => values.get(key)); return result; }},
                put(value, key) {{ const result = request(); dispatch(tx, result, () => {{ values.set(key, value); return undefined; }}); return result; }},
                delete(key) {{ const result = request(); dispatch(tx, result, () => {{ values.delete(key); return undefined; }}); return result; }},
                clear() {{ const result = request(); dispatch(tx, result, () => {{ values.clear(); return undefined; }}); return result; }}
              }};
            }} }};
            return tx;
          }},
          close() {{ closeCount++; }}
        }};
        databases.set(name, database);
      }}
      req.result = database;
      if (isNew) req.onupgradeneeded?.();
      req.onsuccess?.();
    }});
    return req;
  }}
}};
globalThis.window = {{ location: {{ pathname: "/", hash: "" }} }};
globalThis.document = {{}};
Object.defineProperty(globalThis, "indexedDB", {{ configurable: true, value: indexedDB }});
{WEB_RUNTIME_PREAMBLE}
const client = createIndexedDbClient("profile_db", "profiles");
const setResult = await client("set", "ada", "Ada Lovelace");
const readResult = await client("get", "ada");
const missingResult = await client("get", "missing");
const deleteResult = await client("delete", "ada");
const readAfterDelete = await client("get", "ada");
await client("set", "grace", "Grace Hopper");
const clearResult = await client("clear");
const readAfterClear = await client("get", "grace");
const opensBeforeInvalidAction = openCount;
const invalidAction = await client("unknown", "ignored");
const invalidActionDidNotOpen = openCount === opensBeforeInvalidAction;
nextFailure = "error";
const transactionError = await client("get", "ada");
nextFailure = "abort";
const transactionAbort = await client("set", "failed", "value");
failOpen = true;
const openError = await client("get", "ada");
const everySuccessfulOpenClosed = closeCount === transactionCount;
Object.defineProperty(globalThis, "indexedDB", {{ configurable: true, value: undefined }});
const unsupported = await createIndexedDbClient("db", "store")("get", "key");
console.log(JSON.stringify({{ setResult, readResult, missingResult, deleteResult, readAfterDelete, clearResult, readAfterClear, invalidAction, invalidActionDidNotOpen, transactionError, transactionAbort, openError, everySuccessfulOpenClosed, openCount, transactionCount, closeCount, unsupported }}));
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
            r##"{"setResult":"ok","readResult":"Ada Lovelace","missingResult":"","deleteResult":"ok","readAfterDelete":"","clearResult":"ok","readAfterClear":"","invalidAction":"","invalidActionDidNotOpen":true,"transactionError":"","transactionAbort":"","openError":"","everySuccessfulOpenClosed":true,"openCount":12,"transactionCount":11,"closeCount":11,"unsupported":""}"##
        );
    }

    #[test]
    fn browser_storage_cookies_cache_and_quota_helpers_follow_safe_fallbacks() {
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
            r##"const makeStorage = () => {{
  const values = new Map();
  return {{
    values,
    getItem(key) {{ return values.has(String(key)) ? values.get(String(key)) : null; }},
    setItem(key, value) {{ values.set(String(key), String(value)); }},
    removeItem(key) {{ values.delete(String(key)); }},
    clear() {{ values.clear(); }}
  }};
}};
const local = makeStorage();
const session = makeStorage();
globalThis.window = {{ localStorage: local, sessionStorage: session, location: {{ href: "https://example.test/" }} }};
Object.defineProperty(globalThis, "localStorage", {{ configurable: true, value: local }});
Object.defineProperty(globalThis, "sessionStorage", {{ configurable: true, value: session }});
const cookieValues = new Map();
globalThis.document = {{}};
Object.defineProperty(document, "cookie", {{
  configurable: true,
  get() {{ return [...cookieValues].map(([key, value]) => `${{key}}=${{value}}`).join("; "); }},
  set(raw) {{
    const [pair, ...attributes] = raw.split(";");
    const splitAt = pair.indexOf("=");
    const key = pair.slice(0, splitAt);
    const value = pair.slice(splitAt + 1);
    if (attributes.some(attribute => attribute.trim().toLowerCase() === "max-age=0") || attributes.some(attribute => attribute.trim().toLowerCase().startsWith("expires="))) cookieValues.delete(key);
    else cookieValues.set(key, value);
  }}
}});
let cacheValues = new Map();
globalThis.caches = {{
  async open(name) {{
    if (!cacheValues.has(name)) cacheValues.set(name, new Map());
    const entries = cacheValues.get(name);
    return {{
      async put(url, response) {{ entries.set(url, await response.text()); }},
      async match(url) {{ return entries.has(url) ? new Response(entries.get(url)) : undefined; }},
      async delete(url) {{ return entries.delete(url); }}
    }};
  }}
}};
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: {{ storage: {{
  async estimate() {{ return {{ quota: 100, usage: 23 }}; }},
  async persisted() {{ return true; }},
  async persist() {{ return false; }}
}} }} }});
{WEB_RUNTIME_PREAMBLE}
setStorageItem("key", "local value");
const localRead = getStorageItem("key");
removeStorageItem("key");
const localMissing = getStorageItem("key");
setStorageItem("first", "1"); setStorageItem("second", "2"); clearStorage();
setSessionItem("key", "session value");
const sessionRead = getSessionItem("key");
removeSessionItem("key");
const sessionMissing = getSessionItem("key");
setSessionItem("first", "1"); clearSession();
const localStore = createLocalStorageStore("store-key", "default");
const sessionStore = createSessionStorageStore("store-key", "session-default");
const storeValues = [localStore("get"), localStore("set", "saved"), localStore("get"), localStore("remove"), localStore("get"), sessionStore("get"), sessionStore("set", "session-saved"), sessionStore("get")];
setCookie("app+name", "hello world");
const cookieRead = getCookie("app+name");
const cookieStore = createCookieStore("a+b.cookie");
const cookieStoreSet = cookieStore("set", "stored ✓");
const cookieStoreRead = cookieStore("get");
const cookieStoreHas = cookieStore("has");
cookieStore("delete");
const cookieStoreDeleted = cookieStore("get");
const cookieStoreHasDeleted = cookieStore("has");
document.cookie = "bad=%E0%A4%A";
const malformedCookie = getCookie("bad");
const malformedCookieStore = createCookieStore("bad")("get");
removeCookie("app+name");
const cookieRemoved = getCookie("app+name");
const cookieNames = [...cookieValues.keys()];
const storageSupported = [isLocalStorageSupported(), isSessionStorageSupported()];
const cachePutResult = await cachePut("pages", "/hello", "cached text");
const cacheMatchResult = await cacheMatch("pages", "/hello");
const cacheMissingResult = await cacheMatch("pages", "/missing");
const cacheDeleteResult = await cacheDelete("pages", "/hello");
const cacheDeleteMissingResult = await cacheDelete("pages", "/hello");
const storageEstimate = await getStorageEstimate();
const persisted = await isStoragePersisted();
const persistenceRequested = await requestStoragePersistence();
globalThis.caches = {{ async open() {{ throw new Error("denied"); }} }};
globalThis.navigator.storage = {{
  async estimate() {{ throw new Error("denied"); }},
  async persisted() {{ throw new Error("denied"); }},
  async persist() {{ throw new Error("denied"); }}
}};
const denied = [await cachePut("x", "/", "x"), await cacheMatch("x", "/"), await cacheDelete("x", "/"), await getStorageEstimate(), await isStoragePersisted(), await requestStoragePersistence()];
globalThis.caches = undefined;
globalThis.navigator.storage = undefined;
const unsupported = [await cachePut("x", "/", "x"), await cacheMatch("x", "/"), await cacheDelete("x", "/"), await getStorageEstimate(), await isStoragePersisted(), await requestStoragePersistence()];
const quotaFailureStorage = makeStorage();
quotaFailureStorage.getItem = () => {{ throw new Error("denied"); }};
quotaFailureStorage.setItem = () => {{ throw new Error("quota"); }};
Object.defineProperty(globalThis, "localStorage", {{ configurable: true, value: quotaFailureStorage }});
const failingStore = createLocalStorageStore("key", "safe-default");
const quotaFailureFallback = [failingStore("get"), failingStore("set", "x"), getStorageItem("key")];
console.log(JSON.stringify({{ localRead, localMissing, sessionRead, sessionMissing, storeValues, cookieRead, cookieStoreSet, cookieStoreRead, cookieStoreHas, cookieStoreDeleted, cookieStoreHasDeleted, malformedCookie, malformedCookieStore, cookieRemoved, cookieNames, storageSupported, cachePutResult, cacheMatchResult, cacheMissingResult, cacheDeleteResult, cacheDeleteMissingResult, storageEstimate, persisted, persistenceRequested, denied, unsupported, quotaFailureFallback }}));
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
            r##"{"localRead":"local value","localMissing":null,"sessionRead":"session value","sessionMissing":null,"storeValues":["default","saved","saved","","default","session-default","session-saved","session-saved"],"cookieRead":"hello world","cookieStoreSet":"stored ✓","cookieStoreRead":"stored ✓","cookieStoreHas":"true","cookieStoreDeleted":"","cookieStoreHasDeleted":"false","malformedCookie":null,"malformedCookieStore":"","cookieRemoved":null,"cookieNames":["bad"],"storageSupported":[true,true],"cachePutResult":true,"cacheMatchResult":"cached text","cacheMissingResult":"","cacheDeleteResult":true,"cacheDeleteMissingResult":false,"storageEstimate":{"quota":100,"usage":23},"persisted":true,"persistenceRequested":false,"denied":[false,"",false,{"quota":0,"usage":0},false,false],"unsupported":[false,"",false,{"quota":0,"usage":0},false,false],"quotaFailureFallback":["safe-default","safe-default",null]}"##
        );
    }

    #[test]
    fn module_graph_manifest_is_stable_and_preserves_module_boundaries() {
        let program = tyrus_core::ast::Program {
            imports: Vec::new(),
            exports: Vec::new(),
            items: Vec::new(),
            auto_route_exports: Vec::new(),
            module_graph: vec![
                tyrus_core::ast::ModuleGraphModule {
                    path: "src/z.tyr".to_string(),
                    item_range: 1..2,
                    imports: vec![tyrus_core::ast::ModuleGraphImport {
                        source: "tyrus:web".to_string(),
                        resolved_path: None,
                        is_type_only: false,
                    }],
                    exports: Vec::new(),
                },
                tyrus_core::ast::ModuleGraphModule {
                    path: "src/a.tyr".to_string(),
                    item_range: 0..1,
                    imports: vec![tyrus_core::ast::ModuleGraphImport {
                        source: "./types".to_string(),
                        resolved_path: Some("src/types.tyr".to_string()),
                        is_type_only: true,
                    }],
                    exports: vec![tyrus_core::ast::ModuleGraphExport {
                        name: "Page".to_string(),
                        target: "__tyrus_module_0_Page".to_string(),
                    }],
                },
            ],
        };

        let first = emit_module_graph_manifest(&program).unwrap();
        let second = emit_module_graph_manifest(&program).unwrap();
        assert_eq!(first, second);
        assert!(!first.contains(&std::env::current_dir().unwrap().display().to_string()));
        let value: serde_json::Value = serde_json::from_str(&first).unwrap();
        assert_eq!(value["entry"], "app.js");
        assert_eq!(value["modules"][0]["path"], "src/a.tyr");
        assert_eq!(value["modules"][0]["items"]["start"], 0);
        assert_eq!(value["modules"][0]["imports"][0]["typeOnly"], true);
        assert_eq!(
            value["modules"][0]["exports"][0]["symbol"],
            "__tyrus_module_0_Page"
        );
        assert_eq!(
            value["modules"][1]["imports"][0]["resolved"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn web_chunk_names_and_identifier_checks_are_deterministic() {
        assert_eq!(
            web_chunk_file_name("src/pages/HomePage.tyr", "HomePage", b"page-v1"),
            web_chunk_file_name("src/pages/HomePage.tyr", "HomePage", b"page-v1")
        );
        assert_ne!(
            web_chunk_file_name("src/pages/HomePage.tyr", "HomePage", b"page-v1"),
            web_chunk_file_name("src/pages/OtherPage.tyr", "OtherPage", b"page-v1")
        );
        assert_ne!(
            web_chunk_file_name("src/pages/HomePage.tyr", "HomePage", b"page-v1"),
            web_chunk_file_name("src/pages/HomePage.tyr", "HomePage", b"page-v2")
        );
        assert!(web_contains_identifier("h(Page, {})", "h"));
        assert!(!web_contains_identifier("__higher", "h"));
        assert!(!web_contains_identifier("signalValue", "signal"));
    }

    #[test]
    fn module_graph_manifest_lists_lazy_route_chunks() {
        let program = tyrus_core::ast::Program {
            imports: Vec::new(),
            exports: Vec::new(),
            items: Vec::new(),
            auto_route_exports: Vec::new(),
            module_graph: Vec::new(),
        };
        let chunks = vec![super::WebChunk {
            file_name: "HomePage-12345678.js".to_string(),
            css_file_name: Some("HomePage-style-12345678.css".to_string()),
            css_source: Some(".home { color: red; }".to_string()),
            module_path: "src/pages/HomePage.tyr".to_string(),
            export_name: "HomePage".to_string(),
            symbol: "__tyrus_module_1_HomePage".to_string(),
            source: String::new(),
            source_map: None,
        }];
        let manifest = emit_module_graph_manifest_with_chunks(&program, &chunks).unwrap();
        let value: serde_json::Value = serde_json::from_str(&manifest).unwrap();
        assert_eq!(value["version"], 3);
        assert_eq!(
            value["lazyChunks"][0]["file"],
            "chunks/HomePage-12345678.js"
        );
        assert_eq!(value["dynamicImports"][0]["from"], "app.js");
        assert_eq!(value["dynamicImports"][0]["to"], "src/pages/HomePage.tyr");
        assert_eq!(
            value["dynamicImports"][0]["file"],
            "chunks/HomePage-12345678.js"
        );
        assert_eq!(value["lazyChunks"][0]["module"], "src/pages/HomePage.tyr");
        assert_eq!(value["lazyChunks"][0]["export"], "HomePage");
        assert_eq!(
            value["lazyChunks"][0]["css"],
            "chunks/HomePage-style-12345678.css"
        );
    }

    #[test]
    fn route_component_module_is_emitted_as_a_dynamic_chunk() {
        let source = r#"function __tyrus_module_1_HomePage() { return <div>Home</div>; }
function main() { const route = <Route path="/" component={__tyrus_module_1_HomePage} />; }"#;
        let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
        let mut program = tyrus_core::parser::Parser::new(tokens)
            .parse_program()
            .expect("source should parse");
        program
            .module_graph
            .push(tyrus_core::ast::ModuleGraphModule {
                path: "src/pages/HomePage.tyr".to_string(),
                item_range: 0..1,
                imports: Vec::new(),
                exports: vec![tyrus_core::ast::ModuleGraphExport {
                    name: "HomePage".to_string(),
                    target: "__tyrus_module_1_HomePage".to_string(),
                }],
            });
        let project_dir =
            std::env::temp_dir().join(format!("tyrus-web-chunks-{}", std::process::id()));
        let pages_dir = project_dir.join("src/pages");
        std::fs::create_dir_all(&pages_dir).expect("temporary page directory should be created");
        std::fs::write(pages_dir.join("HomePage.tyr"), source)
            .expect("page source should be written");
        std::fs::write(pages_dir.join("HomePage.css"), ".title { color: red; }")
            .expect("page stylesheet should be written");
        let bundle = super::emit_web_bundle_with_chunks(&program, &project_dir, &[])
            .expect("route bundle should emit");
        assert_eq!(bundle.chunks.len(), 1);
        assert_eq!(
            bundle.chunks[0].file_name,
            web_chunk_file_name(
                "src/pages/HomePage.tyr",
                "HomePage",
                bundle.chunks[0].source.as_bytes()
            )
        );
        assert!(!bundle.app_js.contains("const __tyrus_module_1_HomePage ="));
        assert!(bundle.app_js.contains("import(\"./chunks/HomePage-"));
        assert!(
            bundle
                .app_js
                .contains("get component() { return __tyrus_lazy_0; }")
        );
        assert!(bundle.app_js.contains("Loading page"));
        assert!(bundle.app_js.contains("Retry"));
        assert!(bundle.app_js.contains("let started = false;"));
        assert!(
            bundle
                .app_js
                .contains("return () => {\n    const state = __tyrus_lazy_read_0();")
        );
        assert!(
            bundle
                .app_js
                .contains("started = false; __tyrus_lazy_write_0")
        );
        assert!(bundle.app_js.contains("__tyrus_load_chunk_css"));
        assert!(!bundle.css.contains("data-tyr=\"HomePage\""));
        assert!(bundle.chunks[0].css_file_name.is_some());
        assert!(
            bundle.chunks[0]
                .css_source
                .as_ref()
                .unwrap()
                .contains("HomePage")
        );
        assert!(
            bundle.chunks[0]
                .source
                .contains("const __tyrus_module_1_HomePage =")
        );
        assert!(
            bundle.chunks[0]
                .source
                .contains("export { __tyrus_module_1_HomePage as HomePage }")
        );
        assert!(bundle.chunks[0].source.contains("from \"../app.js\""));
        std::fs::remove_dir_all(&project_dir).expect("temporary project should be removed");
    }

    #[test]
    fn nested_reactive_component_slots_keep_route_replacement_anchors() {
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
            r##"class Node {{
  constructor(name, text = "", type = 1) {{ this.nodeName = name; this.nodeValue = text; this.nodeType = type; this.childNodes = []; this.parentNode = null; this.style = {{}}; }}
  appendChild(node) {{ if (node.parentNode) node.parentNode.removeChild(node); this.childNodes.push(node); node.parentNode = this; return node; }}
  removeChild(node) {{ const index = this.childNodes.indexOf(node); if (index >= 0) this.childNodes.splice(index, 1); node.parentNode = null; return node; }}
  replaceChildren(...nodes) {{ for (const child of this.childNodes) child.parentNode = null; this.childNodes = []; for (const node of nodes) this.appendChild(node); }}
  setAttribute() {{}} removeAttribute() {{}}
  get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.childNodes.map(child => child.textContent).join(""); }}
}}
const root = new Node("root");
const document = {{ querySelector() {{ return root; }}, createElement(name) {{ return new Node(name); }}, createTextNode(text) {{ return new Node("#text", String(text), 3); }} }};
{}
const [loaded, setLoaded] = signal(false);
const [route, setRoute] = signal("home");
const HomePage = () => h("p", {{}}, "Home page");
const InspectorPage = () => h("p", {{}}, "Inspector page");
const LazyHome = () => () => loaded() ? h(HomePage, {{}}) : h("p", {{}}, "Loading page…");
const RouteBoundary = () => () => route() === "home" ? h(LazyHome, {{}}) : h(InspectorPage, {{}});
const dispose = mount(root, h(RouteBoundary, {{}}));
const loadingVisible = root.textContent === "Loading page…";
setLoaded(true);
const loadedPageVisible = root.textContent === "Home page";
setRoute("inspector");
const routeReplacementVisible = root.textContent === "Inspector page";
dispose();
console.log(JSON.stringify({{ loadingVisible, loadedPageVisible, routeReplacementVisible, unmounted: root.textContent === "" }}));
"##,
            WEB_RUNTIME_PREAMBLE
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
            r#"{"loadingVisible":true,"loadedPageVisible":true,"routeReplacementVisible":true,"unmounted":true}"#
        );
    }

    #[test]
    fn reactive_inspector_runtime_is_emitted_only_for_dev_builds() {
        let source = "function main() {}";
        let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
        let program = tyrus_core::parser::Parser::new(tokens)
            .parse_program()
            .expect("source should parse");
        let project_dir = std::env::temp_dir().join("tyrus-web-inspector-emission");
        let production = emit_web_bundle_with_devtools(&program, &project_dir, &[], false)
            .expect("production web bundle should emit");
        let development = emit_web_bundle_with_devtools(&program, &project_dir, &[], true)
            .expect("development web bundle should emit");
        assert!(!production.app_js.contains("__tyrus_debug_data"));
        assert!(!production.app_js.contains("__TYRUS_WEB_DEVTOOLS__"));
        assert!(development.app_js.contains("__tyrus_debug_data"));
        assert!(development.app_js.contains("__TYRUS_WEB_DEVTOOLS__"));
        assert!(development.app_js.contains("signal-update"));
        assert!(development.app_js.contains("effect-run"));
        assert!(
            development
                .app_js
                .contains("debugResource.status = \"pending\"")
        );
        assert!(development.app_js.contains("computed-unchanged"));
    }

    #[test]
    fn development_bundle_emits_source_maps_for_tyrus_statements() {
        let root =
            std::env::temp_dir().join(format!("tyrus-web-source-map-{}", std::process::id()));
        let source_dir = root.join("src");
        std::fs::create_dir_all(&source_dir).expect("source directory should be created");
        let source = "const answer = 42;\nprint(answer);\n";
        std::fs::write(source_dir.join("main.tyr"), source).expect("source should be written");
        let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
        let mut program = tyrus_core::parser::Parser::new(tokens)
            .parse_program()
            .expect("source should parse");
        program.module_graph = vec![tyrus_core::ast::ModuleGraphModule {
            path: "src/main.tyr".to_string(),
            item_range: 0..program.items.len(),
            imports: Vec::new(),
            exports: Vec::new(),
        }];
        let bundle = emit_web_bundle_with_devtools(&program, &root, &[], true)
            .expect("development bundle should be emitted");
        let map = bundle
            .source_map
            .expect("development bundle should have a source map");
        let map: serde_json::Value =
            serde_json::from_str(&map).expect("source map should be valid JSON");
        assert_eq!(map["version"], 3);
        assert_eq!(map["file"], "app.js");
        assert_eq!(map["sources"][0], "src/main.tyr");
        assert_eq!(map["sourcesContent"][0], source);
        assert!(!map["x_tyrusMappings"].as_array().unwrap().is_empty());
        assert!(bundle.app_js.contains("sourceMappingURL=app.js.map"));
        assert!(bundle.app_js.contains("window.__TYRUS_WEB_SOURCE_MAPS__"));
        std::fs::remove_dir_all(root).expect("temporary project should be removed");
    }

    #[test]
    fn reactive_inspector_traces_a_signal_computed_effect_chain_without_changing_execution() {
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
            r#"{}
const [source, setSource] = signal(1);
const doubled = computed(() => source() * 2);
const observed = [];
const dispose = effect(() => observed.push(doubled()));
setSource(2);
const [chooseLeft, setChooseLeft] = signal(true);
const [left] = signal(1);
const [right] = signal(2);
const branches = [];
const disposeDynamic = effect(() => branches.push(chooseLeft() ? left() : right()));
setChooseLeft(false);
const snapshot = __tyrus_debug_snapshot();
const computedRecord = snapshot.signals.find(item => item.kind === "computed");
const downstreamEffect = snapshot.effects.find(item => item.computedSignal === null);
const report = {{ value: computedRecord.value, observed: observed.slice(), tracedValue: computedRecord.value, dependencyRecorded: downstreamEffect.dependencies.includes(computedRecord.id), effectRuns: downstreamEffect.runs, updateEvents: snapshot.timeline.filter(item => item.type === "signal-update").length > 0, dynamicDependencies: snapshot.timeline.some(item => item.type === "dynamic-dependencies"), locationRecorded: Boolean(computedRecord.location && computedRecord.location.line > 0 && computedRecord.location.column > 0), branches }};
disposeDynamic();
dispose();
setSource(3);
report.noRunAfterDispose = observed.length === 2;
console.log(JSON.stringify(report));
"#,
            web_runtime_preamble_with_devtools()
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
            r#"{"value":4,"observed":[2,4],"tracedValue":4,"dependencyRecorded":true,"effectRuns":2,"updateEvents":true,"dynamicDependencies":true,"locationRecorded":true,"branches":[1,2],"noRunAfterDispose":true}"#
        );
    }

    #[test]
    fn geolocation_watch_stops_with_its_owner_and_manual_clear_disables_late_callbacks() {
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
            r#"const watches = [];
const cleared = [];
const navigator = {{ geolocation: {{
  watchPosition(success) {{ const id = watches.length + 1; watches.push({{ id, success }}); return id; }},
  clearWatch(id) {{ cleared.push(id); }}
}} }};
{}
let callbacks = 0;
let callbackCleanup = false;
const dispose = createRoot((disposeRoot) => {{ watchPosition(() => {{ callbacks++; onCleanup(() => callbackCleanup = true); }}); return disposeRoot; }});
watches[0].success({{ coords: {{ latitude: 1, longitude: 2, accuracy: 3 }} }});
dispose();
watches[0].success({{ coords: {{ latitude: 4, longitude: 5, accuracy: 6 }} }});
const ownerCleanupWorks = callbacks === 1 && cleared.includes(1) && callbackCleanup;
const manualId = watchPosition(() => callbacks++);
clearWatch(manualId);
watches[1].success({{ coords: {{ latitude: 7, longitude: 8, accuracy: 9 }} }});
console.log(JSON.stringify({{ ownerCleanupWorks, manualCleanupWorks: callbacks === 1 && cleared.includes(manualId) }}));
"#,
            WEB_RUNTIME_PREAMBLE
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
            r#"{"ownerCleanupWorks":true,"manualCleanupWorks":true}"#
        );
    }

    #[test]
    fn media_permission_probes_stop_every_returned_track() {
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
            r#"const stopped = {{ user: 0, display: 0 }};
const makeStream = (kind) => ({{ getTracks: () => [{{ stop: () => stopped[kind]++ }}, {{ stop: () => stopped[kind]++ }}] }});
const navigator = {{ mediaDevices: {{
  async getUserMedia() {{ return makeStream("user"); }},
  async getDisplayMedia() {{ return makeStream("display"); }}
}} }};
{}
const userGranted = await getUserMedia(true, true);
const displayGranted = await getDisplayMedia();
console.log(JSON.stringify({{ userGranted, displayGranted, userTracksStopped: stopped.user === 2, displayTracksStopped: stopped.display === 2 }}));
"#,
            WEB_RUNTIME_PREAMBLE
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
            r#"{"userGranted":true,"displayGranted":true,"userTracksStopped":true,"displayTracksStopped":true}"#
        );
    }

    #[test]
    fn socket_and_worker_callbacks_restore_their_owner_and_stop_after_disposal() {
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
            r#"const resources = [];
class MockResource {{ constructor(url) {{ this.url = url; resources.push(this); }} close() {{ this.closed = true; }} terminate() {{ this.closed = true; }} }}
globalThis.WebSocket = MockResource;
globalThis.EventSource = MockResource;
globalThis.Worker = MockResource;
{}
let callbackRuns = 0;
let callbackCleanup = 0;
const dispose = createRoot((disposeRoot) => {{
  createWebSocket("ws://example.test", () => {{ callbackRuns++; onCleanup(() => callbackCleanup++); }});
  createEventSource("https://example.test/events", () => {{ callbackRuns++; onCleanup(() => callbackCleanup++); }});
  createWorker("worker.js", () => {{ callbackRuns++; onCleanup(() => callbackCleanup++); }});
  return disposeRoot;
}});
for (const resource of resources) resource.onmessage({{ data: "before" }});
const callbacksRestoredOwner = callbackRuns === 3;
dispose();
for (const resource of resources) resource.onmessage({{ data: "after" }});
console.log(JSON.stringify({{ callbacksRestoredOwner, callbackCleanupRuns: callbackCleanup, resourcesClosed: resources.every(resource => resource.closed), callbacksIgnoredAfterDispose: callbackRuns === 3 }}));
"#,
            WEB_RUNTIME_PREAMBLE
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
            r#"{"callbacksRestoredOwner":true,"callbackCleanupRuns":3,"resourcesClosed":true,"callbacksIgnoredAfterDispose":true}"#
        );
    }

    #[test]
    fn sanitize_html_removes_executable_markup_and_keeps_safe_formatting() {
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
            r##"function text(value) {{ return {{ nodeType: 3, nodeValue: value, childNodes: [] }}; }}
function element(name, attributes = [], children = []) {{
  return {{ nodeType: 1, localName: name, attributes: attributes.map(([name, value]) => ({{ name, value }})), childNodes: children }};
}}
const parsedBody = {{ childNodes: [
  text("Hello "),
  element("strong", [["onclick", "alert(1)"], ["style", "background:url(javascript:alert(1))"], ["id", "globalName"], ["class", "safe"]], [text("bold")]),
  element("script", [], [text("alert(1)")]),
  element("style", [], [text(".unsafe {{ color: red; }}")]),
  element("iframe", [], [text("embedded content")]),
  element("a", [["href", "java\nscript:alert(1)"], ["onclick", "alert(2)"]], [text("blocked link")]),
  element("a", [["href", "/docs"], ["target", "_BLANK"], ["rel", "opener external"]], [text("docs")]),
  element("x-widget", [], [element("em", [], [text("kept child")])]),
  element("img", [["src", "data:text/html,unsafe"], ["alt", "image"]])
] }};
class DOMParser {{ parseFromString() {{ return {{ body: parsedBody }}; }} }}
function escape(value) {{ return String(value).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/\"/g, "&quot;"); }}
function serialize(node) {{
  if (node.nodeType === 3) return escape(node.nodeValue);
  const attributes = Array.from(node.attributes.entries()).map(([name, value]) => ` ${{name}}="${{escape(value)}}"`).join("");
  if (["br", "hr", "img"].includes(node.localName)) return `<${{node.localName}}${{attributes}}>`;
  return `<${{node.localName}}${{attributes}}>${{node.childNodes.map(serialize).join("")}}</${{node.localName}}>`;
}}
const document = {{
  createTextNode(value) {{ return text(value); }},
  createElement(name) {{
    const attributes = new Map();
    const node = {{ nodeType: 1, localName: name, attributes, childNodes: [],
      appendChild(child) {{ this.childNodes.push(child); }},
      setAttribute(key, value) {{ attributes.set(key, value); }},
      getAttribute(key) {{ return attributes.has(key) ? attributes.get(key) : null; }},
      get innerHTML() {{ return this.childNodes.map(serialize).join(""); }}
    }};
    return node;
  }}
}};
{WEB_RUNTIME_PREAMBLE}
const safe = sanitizeHtml("untrusted input");
console.log(JSON.stringify({{ safe, rejectsJavascript: !__tyrus_safe_html_url("java\\nscript:alert(1)"), allowsRelative: __tyrus_safe_html_url("/docs"), rawHtmlPreservesSanitizedOutput: rawHtml(safe).__rawHtml === safe }}));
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
            r#"{"safe":"Hello <strong class=\"safe\">bold</strong><a>blocked link</a><a href=\"/docs\" target=\"_BLANK\" rel=\"external noopener noreferrer\">docs</a><em>kept child</em><img alt=\"image\">","rejectsJavascript":true,"allowsRelative":true,"rawHtmlPreservesSanitizedOutput":true}"#
        );
    }

    #[test]
    fn form_state_rejects_prototype_keys_and_preserves_submission_state() {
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
            r##"{WEB_RUNTIME_PREAMBLE}
const form = createForm('{{"name":"Ada","age":"0","__proto__":{{"polluted":true}}}}');
form("setValue", '{{"name":"Grace","age":"18","constructor":"blocked","__proto__":{{"polluted":true}}}}');
form("setValue", "not-json");
form("setError", '{{"name":"Required","prototype":"blocked"}}');
form("setTouched", "name");
form("setSubmitting", "true");
const stateBeforeReset = {{
  name: form("getValue", "name"),
  dirty: form("isDirty"),
  dangerousInitialValue: form("getValue", "__proto__"),
  dangerousUpdate: form("getValue", "constructor"),
  error: form("getError", "name"),
  valid: form("isValid"),
  touched: form("getTouched", "name"),
  submitting: form("isSubmitting"),
  prototypeUntouched: ({{}}).polluted === undefined
}};
form("touchAll");
const touchedAll = {{ name: form("getTouched", "name"), age: form("getTouched", "age") }};
form("clearErrors");
const afterClear = {{ valid: form("isValid"), touched: form("getTouched", "name") }};
form("reset");
console.log(JSON.stringify({{ stateBeforeReset, touchedAll, afterClear, reset: {{ name: form("getValue", "name"), age: form("getValue", "age"), submitting: form("isSubmitting"), touched: form("getTouched", "name") }} }}));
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
            r#"{"stateBeforeReset":{"name":"Grace","dirty":"true","dangerousInitialValue":"","dangerousUpdate":"","error":"Required","valid":"false","touched":"true","submitting":"true","prototypeUntouched":true},"touchedAll":{"name":"true","age":"true"},"afterClear":{"valid":"true","touched":"true"},"reset":{"name":"Ada","age":"0","submitting":"false","touched":"false"}}"#
        );
    }

    #[test]
    fn form_helpers_preserve_repeated_fields_and_validate_numeric_boundaries() {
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
            r##"class HTMLFormElement {{}}
class File {{ constructor(name, type, size) {{ this.name = name; this.type = type; this.size = size; this.lastModified = 42; }} }}
class FormData {{
  constructor() {{}}
  forEach(callback) {{ callback("first", "tag"); callback("second", "tag"); callback("safe", "__proto__"); callback(new File("report.pdf", "application/pdf", 12), "attachment"); }}
}}
const formElement = new HTMLFormElement();
const document = {{ querySelector: () => formElement }};
{WEB_RUNTIME_PREAMBLE}
const formData = JSON.parse(getFormData("#form"));
const minZero = createFieldValidator("min", "0");
const maxZero = createFieldValidator("max", "0");
const minLengthZero = createFieldValidator("minLength", "0");
const invalidMin = createFieldValidator("min", "not-a-number");
console.log(JSON.stringify({{
  repeatedValues: formData.tag,
  safeSpecialField: formData.__proto__,
  fileMetadata: formData.attachment,
  minZeroAcceptsZero: minZero("0") === "",
  minZeroRejectsNegative: minZero("-1") !== "",
  maxZeroAcceptsZero: maxZero("0") === "",
  maxZeroRejectsPositive: maxZero("1") !== "",
  rejectsNonNumeric: minZero("abc") !== "",
  rejectsInvalidRuleParameter: invalidMin("1") !== "",
  zeroLengthBoundary: minLengthZero("") === ""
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
            r#"{"repeatedValues":["first","second"],"safeSpecialField":"safe","fileMetadata":{"name":"report.pdf","type":"application/pdf","size":12,"lastModified":42},"minZeroAcceptsZero":true,"minZeroRejectsNegative":true,"maxZeroAcceptsZero":true,"maxZeroRejectsPositive":true,"rejectsNonNumeric":true,"rejectsInvalidRuleParameter":true,"zeroLengthBoundary":true}"#
        );
    }

    #[test]
    fn router_links_preserve_native_clicks_and_expose_accessible_active_state() {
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
        let script = [
            r##"let currentUrl = new URL("https://tyrus.test/start");
const pushes = [];
const browserLocation = {
  get href() { return currentUrl.href; },
  get origin() { return currentUrl.origin; },
  get protocol() { return currentUrl.protocol; },
  get pathname() { return currentUrl.pathname; },
  get search() { return currentUrl.search; },
  get hash() { return currentUrl.hash; },
  set hash(value) { currentUrl.hash = value; }
};
const window = {
  location: browserLocation,
  history: { pushState(_state, _title, to) { pushes.push(String(to)); currentUrl = new URL(to, currentUrl); } },
  addEventListener() {},
  removeEventListener() {}
};
function click(overrides = {}) {
  return { button: 0, defaultPrevented: false, preventDefault() { this.defaultPrevented = true; }, ...overrides };
}
"##,
            WEB_RUNTIME_PREAMBLE,
            r##"
const callbackOrder = [];
const link = Link({ to: "/next", className: "nav-link", id: "next-link", "aria-label": "Next page", onClick: (event) => callbackOrder.push(event.defaultPrevented) }, ["Next"]);
const plainClick = click();
link.props.onClick(plainClick);
const plainNavigation = plainClick.defaultPrevented && browserLocation.pathname === "/next" && pushes.length === 1;
const nativeAttributesForwarded = link.props.id === "next-link" && link.props["aria-label"] === "Next page" && link.props.class === "nav-link";

const modifiedEvent = click({ ctrlKey: true });
Link({ to: "/modified" }).props.onClick(modifiedEvent);
const modifiedClickPreserved = !modifiedEvent.defaultPrevented && browserLocation.pathname === "/next";
const blankLink = Link({ to: "/new-tab", target: "_BLANK", rel: "opener external" });
const targetEvent = click();
blankLink.props.onClick(targetEvent);
const targetPreserved = !targetEvent.defaultPrevented && blankLink.props.rel === "external noopener";
const downloadEvent = click();
Link({ to: "/file", download: true }).props.onClick(downloadEvent);
const downloadPreserved = !downloadEvent.defaultPrevented;
const externalEvent = click();
Link({ to: "https://outside.test/page" }).props.onClick(externalEvent);
const externalPreserved = !externalEvent.defaultPrevented;
const fragmentEvent = click();
Link({ to: "/next#section" }).props.onClick(fragmentEvent);
const fragmentPreserved = !fragmentEvent.defaultPrevented;
const preventedEvent = click();
Link({ to: "/prevented", onClick: (event) => event.preventDefault() }).props.onClick(preventedEvent);
const userCanPreventNavigation = preventedEvent.defaultPrevented && browserLocation.pathname === "/next";
const callbackRunsBeforeRouter = callbackOrder[0] === false;

__tyrus_router_set_path("/docs/guide");
const nested = NavLink({ to: "/docs?tab=api", class: "nav-item", activeClass: "selected" }, ["Docs"]);
const nestedActive = nested.props.class() === "nav-item selected" && nested.props["aria-current"]() === "page";
const exact = NavLink({ to: "/docs", class: "nav-item", activeClass: "selected", exact: true }, ["Docs"]);
const exactInitiallyInactive = exact.props.class() === "nav-item" && exact.props["aria-current"]() === null;
__tyrus_router_set_path("/docs");
const exactUpdatesReactively = exact.props.class() === "nav-item selected" && exact.props["aria-current"]() === "page";
const customAriaCurrent = NavLink({ to: "/docs", "aria-current": "location" }).props["aria-current"]() === "location";

currentUrl.hash = "#/start";
__tyrus_router_set_path("/start");
const hashLink = Link({ to: "/hash-target" });
const hashHrefCorrect = hashLink.props.href === "#/hash-target";
const hashEvent = click();
hashLink.props.onClick(hashEvent);
const hashNavigation = hashEvent.defaultPrevented && browserLocation.hash === "#/hash-target";
let prefetchCount = 0;
const LazyRoute = () => null;
LazyRoute.__tyrusPrefetch = () => prefetchCount++;
Routes({}, [Route({ path: "/reports", component: LazyRoute })]);
const prefetchLink = Link({ to: "/reports", prefetch: true });
prefetchLink.props.onPointerEnter({ type: "pointerenter" });
const optInPrefetchWorks = prefetchCount === 1 && prefetchLink.props.prefetch === undefined;
prefetchLink.props.onFocus({ type: "focus" });
const focusPrefetchWorks = prefetchCount === 2;
NavLink({ to: "/reports", prefetch: true }).props.onPointerEnter({ type: "pointerenter" });
const navLinkPrefetchWorks = prefetchCount === 3;
Link({ to: "/reports" }).props.onPointerEnter?.({ type: "pointerenter" });
const prefetchIsOptIn = prefetchCount === 3;

console.log(JSON.stringify({ plainNavigation, nativeAttributesForwarded, modifiedClickPreserved, targetPreserved, downloadPreserved, externalPreserved, fragmentPreserved, userCanPreventNavigation, callbackRunsBeforeRouter, nestedActive, exactInitiallyInactive, exactUpdatesReactively, customAriaCurrent, hashHrefCorrect, hashNavigation, optInPrefetchWorks, focusPrefetchWorks, navLinkPrefetchWorks, prefetchIsOptIn }));
"##,
        ]
        .join("\n");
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
            r#"{"plainNavigation":true,"nativeAttributesForwarded":true,"modifiedClickPreserved":true,"targetPreserved":true,"downloadPreserved":true,"externalPreserved":true,"fragmentPreserved":true,"userCanPreventNavigation":true,"callbackRunsBeforeRouter":true,"nestedActive":true,"exactInitiallyInactive":true,"exactUpdatesReactively":true,"customAriaCurrent":true,"hashHrefCorrect":true,"hashNavigation":true,"optInPrefetchWorks":true,"focusPrefetchWorks":true,"navLinkPrefetchWorks":true,"prefetchIsOptIn":true}"#
        );
    }

    #[test]
    fn click_away_respects_composed_paths_and_focus_trap_restores_focus() {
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
            r##"const window = {{ location: {{ pathname: "/", search: "", hash: "" }}, history: {{ pushState() {{}} }}, addEventListener() {{}}, removeEventListener() {{}} }};
const clickListeners = new Set();
const inside = {{ contains(target) {{ return target === this || target.parent === this; }} }};
const outside = {{}};
const previousFocus = {{ isConnected: true, focus() {{ document.activeElement = this; }} }};
const first = {{ focus() {{ document.activeElement = this; }} }};
const last = {{ focus() {{ document.activeElement = this; }} }};
let focusables = [first, last];
const trapListeners = new Map();
const attributes = new Set();
const container = {{
  addEventListener(name, callback) {{ trapListeners.set(name, callback); }},
  removeEventListener(name, callback) {{ if (trapListeners.get(name) === callback) trapListeners.delete(name); }},
  querySelectorAll() {{ return focusables; }},
  hasAttribute(name) {{ return attributes.has(name); }},
  setAttribute(name) {{ attributes.add(name); }},
  removeAttribute(name) {{ attributes.delete(name); }},
  focus() {{ document.activeElement = this; }}
}};
const document = {{
  activeElement: previousFocus,
  querySelector(selector) {{ return selector === "#inside" ? inside : (selector === "#trap" ? container : null); }},
  addEventListener(name, callback) {{ if (name === "click") clickListeners.add(callback); }},
  removeEventListener(name, callback) {{ if (name === "click") clickListeners.delete(callback); }}
}};
{WEB_RUNTIME_PREAMBLE}
let clickAwayCount = 0;
const disposeClickAway = createClickAwayListener("#inside", () => clickAwayCount++);
for (const listener of clickListeners) listener({{ target: outside, composedPath: () => [outside] }});
for (const listener of clickListeners) listener({{ target: outside, composedPath: () => [outside, inside] }});
for (const listener of clickListeners) listener({{ target: {{ parent: inside }} }});
disposeClickAway();
const clickAwayCountCorrect = clickAwayCount === 1 && clickListeners.size === 0;
const disposeTrap = createFocusTrapContainer("#trap");
const initialFocusIsInside = document.activeElement === first;
const preventable = () => ({{ prevented: false, preventDefault() {{ this.prevented = true; }} }});
document.activeElement = first;
const shiftAtFirst = preventable();
trapListeners.get("keydown")({{ ...shiftAtFirst, key: "Tab", shiftKey: true }});
const shiftWrapsToLast = document.activeElement === last;
document.activeElement = outside;
const outsideTab = preventable();
trapListeners.get("keydown")({{ ...outsideTab, key: "Tab", shiftKey: false }});
const outsideFocusReturnsInside = document.activeElement === first;
disposeTrap();
const focusRestored = document.activeElement === previousFocus;
focusables = [];
const disposeEmptyTrap = createFocusTrapContainer("#trap");
const emptyTrapIsFocusable = document.activeElement === container && attributes.has("tabindex");
disposeEmptyTrap();
console.log(JSON.stringify({{
  clickAwayCountCorrect,
  initialFocusIsInside,
  shiftWrapsToLast,
  outsideFocusReturnsInside,
  focusRestored,
  emptyTrapIsFocusable,
  temporaryTabIndexRemoved: !attributes.has("tabindex")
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
            r#"{"clickAwayCountCorrect":true,"initialFocusIsInside":true,"shiftWrapsToLast":true,"outsideFocusReturnsInside":true,"focusRestored":true,"emptyTrapIsFocusable":true,"temporaryTabIndexRemoved":true}"#
        );
    }

    #[test]
    fn long_press_cancels_on_movement_and_cleans_up_owned_listeners() {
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
            r##"let nextTimer = 1;
const timers = new Map();
const window = {{
  location: {{ pathname: "/", search: "", hash: "" }},
  history: {{ pushState() {{}} }},
  addEventListener() {{}},
  removeEventListener() {{}},
  setTimeout(callback, delay) {{
  const id = nextTimer++;
  timers.set(id, {{ callback, delay }});
  return id;
  }},
  clearTimeout(id) {{ timers.delete(id); }}
}};
const listeners = new Map();
const element = {{
  addEventListener(name, callback) {{ listeners.set(name, callback); }},
  removeEventListener(name, callback) {{ if (listeners.get(name) === callback) listeners.delete(name); }}
}};
const document = {{ querySelector(selector) {{ return selector === "#target" ? element : null; }} }};
{WEB_RUNTIME_PREAMBLE}
let fired = 0;
let dispose;
createRoot((release) => {{
  dispose = release;
  createLongPressListener("#target", 0, () => fired++);
}});
listeners.get("mousedown")();
const zeroDelayWasPreserved = [...timers.values()][0].delay === 0;
const firstTimer = [...timers.entries()][0];
timers.delete(firstTimer[0]);
firstTimer[1].callback();
listeners.get("touchstart")();
const movedTouchTimer = [...timers.keys()][0];
listeners.get("touchmove")();
const movementCancelledTouch = !timers.has(movedTouchTimer);
listeners.get("touchstart")();
const cancelledTouchTimer = [...timers.keys()][0];
listeners.get("touchcancel")();
const touchCancelClearedTimer = !timers.has(cancelledTouchTimer);
dispose();
console.log(JSON.stringify({{
  zeroDelayWasPreserved,
  fired,
  movementCancelledTouch,
  touchCancelClearedTimer,
  listenersRemoved: listeners.size === 0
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
            r#"{"zeroDelayWasPreserved":true,"fired":1,"movementCancelledTouch":true,"touchCancelClearedTimer":true,"listenersRemoved":true}"#
        );
    }

    #[test]
    fn web_emitter_preserves_try_catch_and_finally_bodies() {
        let source = r#"async function load(): Promise<void> {
    try {
        await fetchData();
        setLoading(false);
    } catch (error: Error) {
        setLoading(false);
        report(error.message);
    } finally {
        finish();
    }
}"#;
        let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
        let program = tyrus_core::parser::Parser::new(tokens)
            .parse_program()
            .expect("source should parse");
        let mut emitter = WebEmitter::new(
            HashMap::new(),
            String::new(),
            HashMap::new(),
            std::path::Path::new("."),
        );
        emitter.emit_program(&program);

        assert!(emitter.output.contains("await fetchData()"));
        assert!(emitter.output.contains("setLoading(false);"));
        assert!(emitter.output.contains("} catch (error) {"));
        assert!(emitter.output.contains("report(error.message);"));
        assert!(emitter.output.contains("} finally {"));
        assert!(emitter.output.contains("finish();"));
    }

    #[test]
    fn web_emitter_unwraps_result_onfail_values() {
        let source = r#"async function load(): Promise<void> {
    const data: string = await fetchData() onfail {
        report(data.message);
        return;
    };
    consume(data);
}"#;
        let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
        let program = tyrus_core::parser::Parser::new(tokens)
            .parse_program()
            .expect("source should parse");
        let mut emitter = WebEmitter::new(
            HashMap::new(),
            String::new(),
            HashMap::new(),
            std::path::Path::new("."),
        );
        emitter.emit_program(&program);

        assert!(emitter.output.contains("const __tyrus_result_at_"));
        assert!(emitter.output.contains(".tag === 1"));
        assert!(emitter.output.contains("const data = __tyrus_result_at_"));
        assert!(emitter.output.contains(".error;"));
        assert!(emitter.output.contains("report(data.message);"));
        assert!(emitter.output.contains("const data = __tyrus_result_at_"));
        assert!(emitter.output.contains(".value;"));
        assert!(emitter.output.contains("consume(data);"));
    }

    #[test]
    fn web_emitter_preserves_resource_status_property_access() {
        let source = r#"const [profile] = resource((signal: unknown): Promise<string> => loadProfile(signal));
print(profile.status);
print(profile.loading);
print(profile.error);"#;
        let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
        let program = tyrus_core::parser::Parser::new(tokens)
            .parse_program()
            .expect("source should parse");
        let mut emitter = WebEmitter::new(
            HashMap::new(),
            String::new(),
            HashMap::new(),
            std::path::Path::new("."),
        );
        emitter.emit_program(&program);

        assert!(emitter.output.contains("profile.status"));
        assert!(emitter.output.contains("profile.loading"));
        assert!(emitter.output.contains("profile.error"));
    }

    #[test]
    fn web_emitter_inlines_only_explicit_public_environment_values() {
        let source = "print(process.env.TYRUS_PUBLIC_API_URL);";
        let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
        let program = tyrus_core::parser::Parser::new(tokens)
            .parse_program()
            .expect("source should parse");
        let public_env = vec![(
            "TYRUS_PUBLIC_API_URL".to_string(),
            Expr::synthetic(ExprKind::StrLit("https://api.example.test".to_string())),
        )];
        let public_env = public_env
            .into_iter()
            .map(|(name, value)| (name, emit_env_literal(&value).unwrap()))
            .collect();
        let mut emitter = WebEmitter::new(
            HashMap::new(),
            String::new(),
            public_env,
            std::path::Path::new("."),
        );
        emitter.emit_program(&program);

        assert!(
            emitter
                .output
                .contains("print(\"https://api.example.test\")")
        );
        assert!(!emitter.output.contains("process.env"));
    }

    #[test]
    fn web_bundle_rejects_private_environment_access() {
        let tokens =
            tyrus_core::lexer::lex("print(process.env.PRIVATE_TOKEN);").expect("source should lex");
        let program = tyrus_core::parser::Parser::new(tokens)
            .parse_program()
            .expect("source should parse");

        let error = emit_web_bundle(&program, std::path::Path::new("target/test-web-env"), &[])
            .expect_err("private environment values must not enter browser bundles");
        assert!(error.contains("private `process.env` variables"));
    }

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
dispose();
channels[0].dispatch("after disposal");
dispatch("window", "paste", {{ clipboardData: {{ getData() {{ return "late paste"; }} }} }});
dispatch("document", "visibilitychange");
console.log(JSON.stringify({{
  announcement: liveRegions.get("__tyrus_live_region").textContent,
  liveRegionAttributes: liveRegions.get("__tyrus_live_region").attributes,
  spoken: window.speechSynthesis.spoken, canceledSpeech: window.speechSynthesis.canceled,
  voices, broadcastSent: channels[0].sent, seenBroadcast, pasted, copied, writtenClipboard,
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
        assert_eq!(actual["copied"], true);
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
globalThis.fetch = async (url) => {{
  requested.push(String(url));
  return {{ arrayBuffer: async () => wasmBytes.buffer }};
}};
const window = {{ location: {{ hash: "", pathname: "/", protocol: "http:" }} }};
{WEB_RUNTIME_PREAMBLE}
const module = await loadWasm("math");
const relativeModule = await loadWasm("./math.wasm");
globalThis.fetch = originalFetch;
console.log(JSON.stringify({{
  requested, cleanedCall: module.fib(), rawCall: module.__tyrus_module_0_fib(),
  relativeCall: relativeModule.fib(), originalExportRetained: typeof module.__tyrus_module_0_fib === "function"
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
            serde_json::json!(["/public/wasm/math.wasm", "/math.wasm"])
        );
        assert_eq!(actual["cleanedCall"], 42);
        assert_eq!(actual["rawCall"], 42);
        assert_eq!(actual["relativeCall"], 42);
        assert_eq!(actual["originalExportRetained"], true);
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
    if (this.fail) error({{ message: "permission denied" }});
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
navigator.geolocation.fail = true;
const positionError = await getCurrentPosition().then(() => "unexpected success", (error) => error.message);
const hmac = await cryptoHmacSha256("key", "message");
const uuid = cryptoRandomUUID();
const fontAvailable = isFontAvailable("Tyrus Sans");
const fontLoaded = await createFontLoader("Tyrus Sans", "/fonts/tyrus.woff2");
const orientationLocked = await lockScreenOrientation("landscape-primary");
unlockScreenOrientation();
unlockScreenOrientationLock();
secureErase(".sensitive");
console.log(JSON.stringify({{
  position, positionError, hmac, uuid, hmacCalls: hmacCalls.length, fontAvailable, fontLoaded, fontsAdded,
  pictureInPictureSupported: isPictureInPictureSupported(), pictureInPictureActive: isPictureInPictureActive(),
  wakeLockSupported: isScreenWakeLockSupported(), webShareSupported: isWebShareSupported(),
  eyeDropperAvailable: isEyeDropperAvailable(), orientation: getScreenOrientation(), orientationLocked,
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
        assert_eq!(actual["position"]["latitude"], 51.5);
        assert_eq!(actual["position"]["longitude"], -0.12);
        assert_eq!(actual["position"]["accuracy"], 8);
        assert_eq!(actual["positionError"], "permission denied");
        assert_eq!(actual["hmac"], "0aff");
        assert_eq!(actual["uuid"], "123e4567-e89b-42d3-a456-426614174000");
        assert_eq!(actual["hmacCalls"], 2);
        assert_eq!(actual["fontAvailable"], true);
        assert_eq!(actual["fontLoaded"], true);
        assert_eq!(actual["fontsAdded"], serde_json::json!(["Tyrus Sans"]));
        assert_eq!(actual["pictureInPictureSupported"], true);
        assert_eq!(actual["pictureInPictureActive"], true);
        assert_eq!(actual["wakeLockSupported"], true);
        assert_eq!(actual["webShareSupported"], true);
        assert_eq!(actual["eyeDropperAvailable"], true);
        assert_eq!(actual["orientation"], "portrait-primary");
        assert_eq!(actual["orientationLocked"], true);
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
class Recognition {{ constructor() {{ this.commands = []; }} start() {{ this.commands.push("start"); }} stop() {{ this.commands.push("stop"); }} abort() {{ this.commands.push("abort"); }} }}
let recognition;
class SpeechRecognition {{ constructor() {{ recognition = new Recognition(); return recognition; }} }}
let resolveDetection;
class BarcodeDetector {{ detect() {{ return new Promise((resolve) => {{ resolveDetection = resolve; }}); }} }}
const video = {{ readyState: 2 }};
const document = {{ querySelector(selector) {{ return selector === "#video" ? video : null; }}, location: {{ href: "https://example.test" }} }};
const navigator = {{ async share(data) {{ this.shared = data; if (this.rejectShare) throw new Error("cancelled"); }} }};
const window = {{ location: {{ hash: "", pathname: "/", protocol: "https:" }}, EyeDropper: class {{ async open() {{ return {{ sRGBHex: "#1a2b3c" }}; }} }}, Notification, SpeechRecognition, BarcodeDetector, requestAnimationFrame: requestFrame, cancelAnimationFrame: cancelFrame }};
const performance = {{ now: () => 0 }};
{WEB_RUNTIME_PREAMBLE}
const eyeColor = await createEyeDropperPicker();
const notificationSent = await createSystemNotification("Build finished", "Ready", "/icon.png");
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
  eyeColor, notificationSent, notificationEvents, shareSent, shareCancelled, shared: navigator.shared,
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
        assert_eq!(actual["eyeColor"], "#1a2b3c");
        assert_eq!(actual["notificationSent"], true);
        assert_eq!(actual["notificationEvents"][0], "request");
        assert_eq!(actual["notificationEvents"][1][0], "Build finished");
        assert_eq!(actual["notificationEvents"][1][1], "Ready");
        assert_eq!(actual["notificationEvents"][1][2], "/icon.png");
        assert_eq!(actual["shareSent"], true);
        assert_eq!(actual["shareCancelled"], false);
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
        assert_eq!(actual["orientationLocked"], true);
        assert_eq!(actual["orientationDenied"], false);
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
class MediaRecorder {{ constructor(value, options) {{ this.stream = value; this.options = options; this.state = "inactive"; }} start() {{ this.state = "recording"; this.ondataavailable({{ data: new Blob(["recorded"], {{ type: this.options.mimeType }}) }}); }} stop() {{ this.state = "inactive"; this.onstop(); }} }}
const anchor = {{ click() {{}} }};
const document = {{ querySelector(selector) {{ return selector === "#canvas" ? canvas : null; }} }};
const URL = {{ createObjectURL(blob) {{ return `blob:recording:${{blob.size}}:${{blob.type}}`; }} }};
const window = {{ location: {{ hash: "", pathname: "/", protocol: "https:" }} }};
{WEB_RUNTIME_PREAMBLE}
const control = createCanvasRecorder("#canvas", "video/webm");
const startResult = await control("start");
const stopResult = await control("stop");
const secondStop = await control("stop");
console.log(JSON.stringify({{ startResult, stopResult, secondStop, trackStops, fps: canvas.fps }}));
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
        assert_eq!(actual["startResult"], "recording");
        assert_eq!(actual["stopResult"], "blob:recording:8:video/webm");
        assert_eq!(actual["secondStop"], "");
        assert_eq!(actual["trackStops"], 1);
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
class Worker {{ constructor(url) {{ this.url = url; worker = this; }} postMessage(data) {{ this.sent = data; }} terminate() {{ this.terminated = true; }} }}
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
const routeLocation = useLocation();
const routeParams = useParams();
console.log(JSON.stringify({{
  visibleResult, viewportObserverDisconnected, focusPrevented, focusWrapped,
  prefetchHref: links[0].href, prefetchRel: links[0].rel, prefetchListenersReleased: Array.from(hoverListeners.values()).every((set) => set.size === 0),
  workerResult, workerSent: worker.sent, workerTerminated: worker.terminated,
  routePath: routeLocation.pathname(), routeSearch: routeLocation.search(), routeHash: routeLocation.hash(),
  routeParamsType: typeof routeParams, routeParamsValue: routeParams()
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
        assert_eq!(actual["workerResult"], "{\"answer\":42}");
        assert_eq!(actual["workerSent"], "{\"task\":1}");
        assert_eq!(actual["workerTerminated"], true);
        assert_eq!(actual["routePath"], "/");
        assert_eq!(actual["routeSearch"], "?q=tyrus");
        assert_eq!(actual["routeHash"], "#top");
        assert_eq!(actual["routeParamsType"], "function");
        assert_eq!(actual["routeParamsValue"], serde_json::json!({}));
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
const offer = JSON.parse(await controller("createoffer"));
const answer = JSON.parse(await controller("createanswer"));
const remoteResult = await controller("setremote", JSON.stringify({{ type: "answer", sdp: "remote-sdp" }}));
const iceResult = await controller("addice", JSON.stringify({{ candidate: "candidate:2" }}));
const closeResult = await controller("close");
console.log(JSON.stringify({{ config: connection.config, local: connection.local, remote: connection.remote, candidate: connection.candidate, candidates, tracks, offer, answer, remoteResult, iceResult, closeResult, closed: connection.closed }}));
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
        assert_eq!(actual["remoteResult"], "ok");
        assert_eq!(actual["iceResult"], "ok");
        assert_eq!(actual["closeResult"], "closed");
        assert_eq!(actual["closed"], true);
    }

    #[test]
    fn transitions_track_concurrent_tasks_and_normalize_thenables() {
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
const deferred = () => {{
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {{ resolve = res; reject = rej; }});
  return {{ promise, resolve, reject }};
}};
const first = deferred();
const second = deferred();
const firstTask = startTransition(() => first.promise);
const secondTask = startTransition(() => second.promise);
const globalPendingDuringBoth = isGlobalPending();
first.resolve("first");
await firstTask;
const globalPendingAfterFirst = isGlobalPending();
second.reject(new Error("second failed"));
let rejection;
try {{ await secondTask; }} catch (error) {{ rejection = error.message; }}
const globalPendingAfterBoth = isGlobalPending();
const [localPending, run] = transition();
const localFirst = deferred();
const localSecond = deferred();
const localFirstTask = run(() => ({{ then: (resolve) => localFirst.promise.then(resolve) }}));
const localSecondTask = run(() => localSecond.promise);
const localPendingDuringBoth = localPending();
localFirst.resolve("local first");
await localFirstTask;
const localPendingAfterFirst = localPending();
localSecond.resolve("local second");
await localSecondTask;
const localPendingAfterBoth = localPending();
let syncError;
try {{ await run(() => {{ throw new Error("sync failed"); }}); }} catch (error) {{ syncError = error.message; }}
console.log(JSON.stringify({{
  globalPendingDuringBoth, globalPendingAfterFirst, globalPendingAfterBoth,
  localPendingDuringBoth, localPendingAfterFirst, localPendingAfterBoth,
  rejection, syncError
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
            r#"{"globalPendingDuringBoth":true,"globalPendingAfterFirst":true,"globalPendingAfterBoth":false,"localPendingDuringBoth":true,"localPendingAfterFirst":true,"localPendingAfterBoth":false,"rejection":"second failed","syncError":"sync failed"}"#
        );
    }

    #[test]
    fn resource_ignores_stale_results_and_results_after_owner_disposal() {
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
const deferred = () => {{
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {{ resolve = res; reject = rej; }});
  return {{ promise, resolve, reject }};
}};
const requests = [];
const signals = [];
let unhandledRejections = 0;
process.on("unhandledRejection", () => {{ unhandledRejections += 1; }});
let read;
let reload;
const dispose = createRoot((disposeRoot) => {{
  [read, reload] = resource((signal) => {{
    const request = deferred();
    requests.push(request);
    signals.push(signal);
    return request.promise;
  }});
  return disposeRoot;
}});
const obsolete = requests[0];
reload();
const firstAbortedAfterReload = signals[0].aborted;
requests[1].resolve("latest");
await Promise.resolve();
obsolete.reject(new Error("obsolete"));
await Promise.resolve();
const valueAfterRace = read();
const pendingAfterRace = read.loading;
reload();
const secondAbortedAfterReload = signals[1].aborted;
requests[2].reject(new Error("current failure"));
await Promise.resolve();
const currentFailure = read.error && read.error.message;
const pendingAfterFailure = read.loading;
reload();
dispose();
const thirdAbortedAfterDispose = signals[3].aborted;
requests[3].resolve("after-dispose");
await Promise.resolve();
const fetchOptions = [];
globalThis.window = {{
  fetch: async (_url, options) => {{
    fetchOptions.push(options);
    return {{ ok: true, json: async () => "ok", text: async () => "ok" }};
  }}
}};
const forwardedSignal = new AbortController().signal;
const getValue = await fetchJson("/resource", forwardedSignal);
const postValue = await postJson("/resource", {{ value: 1 }}, forwardedSignal);
const putValue = await putJson("/resource", {{ value: 2 }}, forwardedSignal);
const patchValue = await patchJson("/resource", {{ value: 3 }}, forwardedSignal);
const deleteValue = await deleteJson("/resource", forwardedSignal);
const textValue = await fetchText("/resource", forwardedSignal);
window.fetch = async () => ({{ ok: false, status: 503, statusText: "Unavailable" }});
const httpFailure = await fetchJson("/unavailable");
const putHttpFailure = await putJson("/unavailable", {{ value: 1 }});
const textHttpFailure = await fetchText("/unavailable");
window.fetch = async () => {{ throw new Error("offline"); }};
const networkFailure = await postJson("/offline", {{ value: 1 }});
window.fetch = async () => ({{ ok: true, json: async () => {{ throw new Error("invalid json"); }} }});
const jsonFailure = await fetchJson("/invalid-json");
const circular = {{}};
circular.self = circular;
const serializationFailure = await postJson("/circular", circular);
window.fetch = async () => {{ throw Object.assign(new Error("aborted"), {{ name: "AbortError" }}); }};
const abortedFailure = await fetchJson("/aborted");
console.log(JSON.stringify({{
  valueAfterRace,
  errorAfterRace: read.error === null,
  pendingAfterRace,
  currentFailure,
  pendingAfterFailure,
  firstAbortedAfterReload,
  secondAbortedAfterReload,
  thirdAbortedAfterDispose,
  fetchJsonForwardsSignal: fetchOptions[0].signal === forwardedSignal,
  postJsonForwardsSignal: fetchOptions[1].signal === forwardedSignal,
  putJsonForwardsSignal: fetchOptions[2].signal === forwardedSignal,
  patchJsonForwardsSignal: fetchOptions[3].signal === forwardedSignal,
  deleteJsonForwardsSignal: fetchOptions[4].signal === forwardedSignal,
  fetchTextForwardsSignal: fetchOptions[5].signal === forwardedSignal,
  fetchHelpersReturnResult: getValue.tag === 0 && getValue.value === "ok" && postValue.tag === 0 && postValue.value === "ok" && putValue.tag === 0 && patchValue.tag === 0 && deleteValue.tag === 0 && textValue.tag === 0 && textValue.value === "ok",
  httpFailure: httpFailure.tag === 1 && httpFailure.error.code === "ERR_WEB_FETCH_HTTP",
  putHttpFailure: putHttpFailure.tag === 1 && putHttpFailure.error.code === "ERR_WEB_PUT_HTTP",
  textHttpFailure: textHttpFailure.tag === 1 && textHttpFailure.error.code === "ERR_WEB_TEXT_HTTP",
  networkFailure: networkFailure.tag === 1 && networkFailure.error.code === "ERR_WEB_POST_REQUEST",
  jsonFailure: jsonFailure.tag === 1 && jsonFailure.error.code === "ERR_WEB_FETCH_JSON",
  serializationFailure: serializationFailure.tag === 1 && serializationFailure.error.code === "ERR_WEB_POST_SERIALIZE",
  abortedFailure: abortedFailure.tag === 1 && abortedFailure.error.code === "ERR_WEB_FETCH_ABORTED",
  valueAfterDispose: read(),
  unhandledRejections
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
            r#"{"valueAfterRace":"latest","errorAfterRace":true,"pendingAfterRace":false,"currentFailure":"current failure","pendingAfterFailure":false,"firstAbortedAfterReload":true,"secondAbortedAfterReload":false,"thirdAbortedAfterDispose":true,"fetchJsonForwardsSignal":true,"postJsonForwardsSignal":true,"putJsonForwardsSignal":true,"patchJsonForwardsSignal":true,"deleteJsonForwardsSignal":true,"fetchTextForwardsSignal":true,"fetchHelpersReturnResult":true,"httpFailure":true,"putHttpFailure":true,"textHttpFailure":true,"networkFailure":true,"jsonFailure":true,"serializationFailure":true,"abortedFailure":true,"valueAfterDispose":"latest","unhandledRejections":0}"#
        );
    }

    #[test]
    fn resource_exposes_pending_success_and_error_states_across_refetch() {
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
const requests = [];
let read;
let refetch;
const dispose = createRoot((disposeRoot) => {{
  [read, refetch] = resource(() => new Promise((resolve, reject) => requests.push({{ resolve, reject }})), "cached");
  return disposeRoot;
}});
const initial = {{ status: read.status, loading: read.loading, value: read(), error: read.error }};
requests[0].resolve("first");
await Promise.resolve();
await Promise.resolve();
const loaded = {{ status: read.status, loading: read.loading, value: read(), error: read.error }};
refetch();
const refreshing = {{ status: read.status, loading: read.loading, value: read() }};
requests[1].reject(new Error("offline"));
await Promise.resolve();
await Promise.resolve();
const failed = {{ status: read.status, loading: read.loading, value: read(), error: read.error.message }};
dispose();
console.log(JSON.stringify({{ initial, loaded, refreshing, failed }}));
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
            r#"{"initial":{"status":"pending","loading":true,"value":"cached","error":null},"loaded":{"status":"success","loading":false,"value":"first","error":null},"refreshing":{"status":"pending","loading":true,"value":"first"},"failed":{"status":"error","loading":false,"value":"first","error":"offline"}}"#
        );
    }

    #[test]
    fn resource_mutate_cancels_pending_work_and_commits_a_successful_value() {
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
const requests = [];
let read;
let refetch;
const dispose = createRoot((disposeRoot) => {{
  [read, refetch] = resource((signal) => new Promise((resolve, reject) => requests.push({{ signal, resolve, reject }})), "cached");
  return disposeRoot;
}});
requests[0].reject(new Error("offline"));
await Promise.resolve();
await Promise.resolve();
const failedBeforeMutation = read.status === "error" && read.error.message === "offline";
refetch();
const pendingBeforeMutation = read.status === "pending" && read.loading;
read.mutate("local");
const committedMutation = read.status === "success" && !read.loading && read.error === null && read() === "local";
const activeRequestAborted = requests[1].signal.aborted;
requests[1].resolve("stale");
await Promise.resolve();
await Promise.resolve();
const staleResultIgnored = read() === "local";
refetch();
const refetchAfterMutation = requests.length === 3 && read.status === "pending" && read() === "local";
requests[2].resolve("fresh");
await Promise.resolve();
await Promise.resolve();
const latestResultApplied = read.status === "success" && read() === "fresh";
dispose();
read.mutate("after-dispose");
const mutationAfterDisposeIgnored = read() === "fresh";
console.log(JSON.stringify({{ failedBeforeMutation, pendingBeforeMutation, committedMutation, activeRequestAborted, staleResultIgnored, refetchAfterMutation, latestResultApplied, mutationAfterDisposeIgnored }}));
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
            r#"{"failedBeforeMutation":true,"pendingBeforeMutation":true,"committedMutation":true,"activeRequestAborted":true,"staleResultIgnored":true,"refetchAfterMutation":true,"latestResultApplied":true,"mutationAfterDisposeIgnored":true}"#
        );
    }

    #[test]
    fn suspense_tracks_late_promises_and_disposes_fallback_and_content_owners() {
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
            r##"
class Node {{
  constructor(name, text = "", type = 1) {{ this.nodeName = name; this.nodeValue = text; this.nodeType = type; this.childNodes = []; this.parentNode = null; this.listeners = {{}}; this.style = {{}}; this.classList = {{ toggle() {{}} }}; }}
  appendChild(node) {{ if (node.nodeType === 11) {{ for (const child of [...node.childNodes]) this.appendChild(child); node.childNodes = []; return node; }} if (node.parentNode) node.parentNode.removeChild(node); this.childNodes.push(node); node.parentNode = this; return node; }}
  replaceChildren(...nodes) {{ for (const child of this.childNodes) child.parentNode = null; this.childNodes = []; for (const node of nodes) this.appendChild(node); }}
  replaceChild(next, old) {{ const index = this.childNodes.indexOf(old); if (index >= 0) {{ this.childNodes[index] = next; old.parentNode = null; next.parentNode = this; }} return old; }}
  removeChild(node) {{ const index = this.childNodes.indexOf(node); if (index >= 0) this.childNodes.splice(index, 1); node.parentNode = null; return node; }}
  addEventListener(name, handler) {{ this.listeners[name] = handler; }}
  dispatch(name) {{ return this.listeners[name] && this.listeners[name]({{ type: name, target: this }}); }}
  setAttribute() {{}} removeAttribute() {{}}
  get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.childNodes.map(child => child.textContent).join(""); }}
}}
const container = new Node("root");
const document = {{ querySelector() {{ return container; }}, createElement(name) {{ return new Node(name); }}, createTextNode(text) {{ return new Node("#text", String(text), 3); }}, createDocumentFragment() {{ return new Node("#fragment", "", 11); }} }};
const window = {{ location: {{ hash: "", pathname: "/", protocol: "http:", search: "" }}, history: {{ pushState() {{}} }}, addEventListener() {{}}, removeEventListener() {{}} }};
{WEB_RUNTIME_PREAMBLE}
const deferred = () => {{ let resolve; const promise = new Promise(done => resolve = done); return {{ promise, resolve }}; }};
const eventWork = deferred();
const mountWork = deferred();
const effectWork = deferred();
let fallbackCleanups = 0;
let contentCleanups = 0;
const Fallback = () => {{ onCleanup(() => fallbackCleanups++); return h("p", {{}}, "waiting"); }};
const Content = () => {{ const [effectStarted, setEffectStarted] = signal(false); onCleanup(() => contentCleanups++); effect(() => effectStarted() ? effectWork.promise : undefined); onMount(() => mountWork.promise); return h("button", {{ onClick: () => {{ setEffectStarted(true); return eventWork.promise; }} }}, "ready"); }};
const unmount = mount(container, Suspense({{ fallback: Fallback }}, [h(Content, {{}})]));
const initialContentVisible = container.textContent === "ready";
container.childNodes[0].childNodes[0].childNodes[0].dispatch("click");
const fallbackVisibleAfterEventPromise = container.textContent === "waiting";
await Promise.resolve();
eventWork.resolve();
await Promise.resolve();
await Promise.resolve();
mountWork.resolve();
await Promise.resolve();
await Promise.resolve();
const fallbackRemainsWhileEffectWorkPending = container.textContent === "waiting";
effectWork.resolve();
await Promise.resolve();
await Promise.resolve();
const contentRestored = container.textContent === "ready";
const fallbackDisposed = fallbackCleanups;
unmount();
console.log(JSON.stringify({{ initialContentVisible, fallbackVisibleAfterEventPromise, fallbackRemainsWhileEffectWorkPending, contentRestored, fallbackDisposed, contentDisposed: contentCleanups }}));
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
            r#"{"initialContentVisible":true,"fallbackVisibleAfterEventPromise":true,"fallbackRemainsWhileEffectWorkPending":true,"contentRestored":true,"fallbackDisposed":1,"contentDisposed":1}"#
        );
    }

    #[test]
    fn error_boundary_captures_sync_and_returned_async_event_failures() {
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
            r##"
class Node {{
  constructor(name, text = "", type = 1) {{ this.nodeName = name; this.nodeValue = text; this.nodeType = type; this.childNodes = []; this.parentNode = null; this.listeners = {{}}; this.style = {{}}; this.classList = {{ toggle() {{}} }}; }}
  appendChild(node) {{ if (node.nodeType === 11) {{ for (const child of [...node.childNodes]) this.appendChild(child); node.childNodes = []; return node; }} this.childNodes.push(node); node.parentNode = this; return node; }}
  replaceChildren(...nodes) {{ for (const child of this.childNodes) child.parentNode = null; this.childNodes = []; for (const node of nodes) this.appendChild(node); }}
  replaceChild(next, old) {{ const index = this.childNodes.indexOf(old); if (index >= 0) {{ this.childNodes[index] = next; old.parentNode = null; next.parentNode = this; }} return old; }}
  addEventListener(name, handler) {{ this.listeners[name] = handler; }}
  dispatch(name) {{ return this.listeners[name] && this.listeners[name]({{ type: name, target: this }}); }}
  setAttribute() {{}} removeAttribute() {{}}
  get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.childNodes.map(child => child.textContent).join(""); }}
}}
const container = new Node("root");
const document = {{ querySelector() {{ return container; }}, createElement(name) {{ return new Node(name); }}, createTextNode(text) {{ return new Node("#text", String(text), 3); }}, createDocumentFragment() {{ return new Node("#fragment", "", 11); }} }};
{WEB_RUNTIME_PREAMBLE}
let fail = true;
const childView = () => ({{ tag: "button", props: {{ onClick: () => {{ if (fail) throw new Error("sync event failure"); }} }}, children: ["child"], __isVNode: true }});
let resetBoundary;
const boundaryView = () => ErrorBoundary({{ fallback: (error, reset) => {{ resetBoundary = reset; return {{ tag: "button", props: {{ onClick: reset }}, children: [error.message], __isVNode: true }}; }} }}, [childView()]);
const unmount = mount(container, boundaryView());
container.childNodes[0].childNodes[0].dispatch("click");
const syncCaptured = container.textContent === "sync event failure";
fail = false;
resetBoundary();
const resetRestoredChildren = container.textContent === "child";
unmount();
const asyncBoundary = ErrorBoundary({{ fallback: (error) => ({{ tag: "p", props: {{}}, children: [error.message], __isVNode: true }}) }}, [{{ tag: "button", props: {{ onClick: () => Promise.reject(new Error("async event failure")) }}, children: ["async"], __isVNode: true }}]);
mount(container, asyncBoundary);
container.childNodes[0].childNodes[0].dispatch("click");
await Promise.resolve();
await Promise.resolve();
const asyncCaptured = container.textContent === "async event failure";
const ResourceChild = () => {{ resource(() => Promise.reject(new Error("resource failure"))); return "pending"; }};
mount(container, ErrorBoundary({{ fallback: (error) => ({{ tag: "p", props: {{}}, children: [error.message], __isVNode: true }}) }}, [{{ tag: ResourceChild, props: {{}}, children: [], __isVNode: true }}]));
await Promise.resolve();
await Promise.resolve();
console.log(JSON.stringify({{ syncCaptured, resetRestoredChildren, asyncCaptured, resourceCaptured: container.textContent === "resource failure" }}));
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
            r#"{"syncCaptured":true,"resetRestoredChildren":true,"asyncCaptured":true,"resourceCaptured":true}"#
        );
    }

    #[test]
    fn mount_returns_idempotent_disposer_and_releases_replaced_roots() {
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
            r##"const container = {{
  children: [],
  replaceChildren(...nodes) {{
    for (const child of this.children) child.parentNode = null;
    this.children = nodes;
    for (const node of nodes) node.parentNode = this;
  }}
}};
const document = {{
  querySelector(selector) {{ return selector === "#app" ? container : null; }},
  createTextNode(value) {{ return {{ nodeType: 3, nodeValue: value, parentNode: null }}; }}
}};
{WEB_RUNTIME_PREAMBLE}
const view = (component) => ({{ tag: component, props: {{}}, children: [], __isVNode: true }});
let cleanupCount = 0;
const First = () => {{ onCleanup(() => cleanupCount++); return "first"; }};
const Second = () => {{ onCleanup(() => cleanupCount++); return "second"; }};
const firstUnmount = mount("#app", view(First));
const firstMounted = container.children[0].nodeValue;
const secondUnmount = mount("#app", view(Second));
const cleanupAfterReplacement = cleanupCount;
const secondMounted = container.children[0].nodeValue;
firstUnmount();
const secondSurvivesStaleUnmount = container.children[0].nodeValue;
secondUnmount();
secondUnmount();
const containerCleared = container.children.length === 0;
const Broken = () => {{ onCleanup(() => cleanupCount++); throw new Error("render failed"); }};
try {{ mount("#app", view(Broken)); }} catch (_) {{}}
console.log(JSON.stringify({{
  firstMounted,
  cleanupAfterReplacement,
  secondMounted,
  secondSurvivesStaleUnmount,
  containerCleared,
  cleanupCount,
  failedMountClearedContainer: container.children.length === 0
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
            r#"{"firstMounted":"first","cleanupAfterReplacement":1,"secondMounted":"second","secondSurvivesStaleUnmount":"second","containerCleared":true,"cleanupCount":3,"failedMountClearedContainer":true}"#
        );
    }

    #[test]
    fn owner_disposal_clears_owned_timers_and_releases_fired_timeouts() {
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
            r##"let nextTimerId = 1;
const activeIntervals = new Set();
const activeTimeouts = new Map();
const clearedIntervals = [];
const clearedTimeouts = [];
const window = {{
  location: {{ hash: "", pathname: "/", protocol: "http:" }},
  setInterval(callback) {{ const id = nextTimerId++; activeIntervals.add(id); return id; }},
  clearInterval(id) {{ activeIntervals.delete(id); clearedIntervals.push(id); }},
  setTimeout(callback) {{ const id = nextTimerId++; activeTimeouts.set(id, callback); return id; }},
  clearTimeout(id) {{ activeTimeouts.delete(id); clearedTimeouts.push(id); }}
}};
{WEB_RUNTIME_PREAMBLE}
let intervalId;
let timeoutId;
let manuallyClearedTimeoutId;
const dispose = createRoot((disposeRoot) => {{
  intervalId = setInterval(() => {{}}, 1000);
  timeoutId = setTimeout(() => {{}}, 1000);
  manuallyClearedTimeoutId = setTimeout(() => {{}}, 1000);
  clearTimeout(manuallyClearedTimeoutId);
  return disposeRoot;
}});
const firedTimeout = activeTimeouts.get(timeoutId);
activeTimeouts.delete(timeoutId);
firedTimeout();
dispose();
dispose();
console.log(JSON.stringify({{
  intervalId,
  timeoutId,
  manuallyClearedTimeoutId,
  activeIntervals: activeIntervals.size,
  activeTimeouts: activeTimeouts.size,
  clearedIntervals,
  clearedTimeouts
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
            r#"{"intervalId":1,"timeoutId":2,"manuallyClearedTimeoutId":3,"activeIntervals":0,"activeTimeouts":0,"clearedIntervals":[1],"clearedTimeouts":[3]}"#
        );
    }

    #[test]
    fn rendered_event_handlers_restore_and_release_their_owner() {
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
            r##"function makeTarget() {{
  const listeners = new Map();
  return {{
    listeners,
    addEventListener(name, handler) {{ if (!listeners.has(name)) listeners.set(name, new Set()); listeners.get(name).add(handler); }},
    removeEventListener(name, handler) {{ listeners.get(name)?.delete(handler); }},
    dispatch(name, event = {{}}) {{ for (const handler of listeners.get(name) || []) handler.call(this, Object.assign({{ target: this }}, event)); }},
    count(name) {{ return listeners.get(name)?.size || 0; }}
  }};
}}
const window = Object.assign(makeTarget(), {{ location: {{ hash: "", pathname: "/", protocol: "http:", search: "" }} }});
const document = {{ createElement() {{ return Object.assign(makeTarget(), {{ appendChild() {{}}, style: {{}}, classList: {{ toggle() {{}} }} }}); }}, createTextNode(value) {{ return {{ nodeType: 3, nodeValue: value }}; }} }};
{WEB_RUNTIME_PREAMBLE}
let dispose;
let disposeHeadingPeer;
let button;
let readField;
let readHeading;
const outsideOwnerHeading = getDeviceHeading();
const listenersOutsideOwner = window.count("deviceorientation");
createRoot((disposeRoot) => {{
  getDeviceHeading();
  disposeHeadingPeer = disposeRoot;
}});
createRoot((disposeRoot) => {{
  dispose = disposeRoot;
  const [field, setField] = signal("");
  readField = field;
  getDeviceHeading();
  readHeading = getDeviceHeading;
  button = render(h("button", {{ onClick: () => deviceOrientation(() => {{}}), "bind:value": field }}));
}});
const clickHandler = button.listeners.get("click").values().next().value;
button.dispatch("click");
window.dispatch("deviceorientation", {{ alpha: 90 }});
button.value = "typed";
button.dispatch("input");
const listenersWhileMounted = button.count("click") + button.count("input") + window.count("deviceorientation");
const bindingUpdated = readField() === "typed";
const headingUpdated = readHeading() === 270;
dispose();
const listenersAfterOwnerDispose = button.count("click") + button.count("input") + window.count("deviceorientation");
disposeHeadingPeer();
const listenersAfterLastOwnerDispose = button.count("click") + button.count("input") + window.count("deviceorientation");
clickHandler.call(button, {{ target: button }});
const listenersAfterStaleCallback = button.count("click") + button.count("input") + window.count("deviceorientation");
console.log(JSON.stringify({{ outsideOwnerHeading, listenersOutsideOwner, listenersWhileMounted, bindingUpdated, headingUpdated, listenersAfterOwnerDispose, listenersAfterLastOwnerDispose, listenersAfterStaleCallback }}));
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
            r#"{"outsideOwnerHeading":0,"listenersOutsideOwner":0,"listenersWhileMounted":4,"bindingUpdated":true,"headingUpdated":true,"listenersAfterOwnerDispose":1,"listenersAfterLastOwnerDispose":0,"listenersAfterStaleCallback":0}"#
        );
    }

    #[test]
    fn owner_disposal_releases_public_event_and_observer_subscriptions() {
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
            r##"function makeTarget() {{
  const listeners = new Map();
  return {{
    listeners,
    addEventListener(name, handler) {{
      if (!listeners.has(name)) listeners.set(name, new Set());
      listeners.get(name).add(handler);
    }},
    removeEventListener(name, handler) {{ listeners.get(name)?.delete(handler); }},
    dispatch(name, event = {{}}) {{ for (const handler of listeners.get(name) || []) handler(event); }},
    count(name) {{ return listeners.get(name)?.size || 0; }}
  }};
}}
const window = Object.assign(makeTarget(), {{
  innerWidth: 800,
  innerHeight: 600,
  scrollX: 0,
  scrollY: 0,
  location: {{ hash: "", pathname: "/", protocol: "http:" }}
}});
const element = makeTarget();
const document = Object.assign(makeTarget(), {{
  querySelector(selector) {{ return selector === "#observed" ? element : null; }}
}});
const resizeObservers = [];
class ResizeObserver {{
  constructor(callback) {{ this.callback = callback; this.disconnected = false; resizeObservers.push(this); }}
  observe() {{}}
  disconnect() {{ this.disconnected = true; }}
}}
window.ResizeObserver = ResizeObserver;
const mutationObservers = [];
class MutationObserver {{
  constructor(callback) {{ this.callback = callback; this.disconnected = false; mutationObservers.push(this); }}
  observe() {{}}
  disconnect() {{ this.disconnected = true; }}
}}
const intersectionObservers = [];
class IntersectionObserver {{
  constructor(callback) {{ this.callback = callback; this.disconnected = false; intersectionObservers.push(this); }}
  observe() {{}}
  disconnect() {{ this.disconnected = true; }}
}}
window.IntersectionObserver = IntersectionObserver;
class BroadcastChannel {{
  constructor() {{ this.target = makeTarget(); }}
  addEventListener(name, handler) {{ this.target.addEventListener(name, handler); }}
  removeEventListener(name, handler) {{ this.target.removeEventListener(name, handler); }}
  postMessage() {{}}
}}
{WEB_RUNTIME_PREAMBLE}
let disposeVisibility;
let channel;
let readWindowSize;
let readWindowScroll;
let readPeerWindowValues;
let onlineCleanupCount = 0;
let primaryOwner;
let observerCallbackCount = 0;
let observerOwnerRestored = true;
let observerCleanupCount = 0;
let broadcastCallbackCount = 0;
let broadcastOwnerRestored = false;
let visibilityCallbackCount = 0;
windowSize();
windowScroll();
const listenersOutsideOwner = window.count("resize") + window.count("scroll");
const dispose = createRoot((disposeRoot) => {{
  primaryOwner = currentOwner;
  disposeVisibility = onVisibilityChange(() => visibilityCallbackCount++);
  onOnlineChange(() => onCleanup(() => onlineCleanupCount++));
  createResizeObserver("#observed", () => {{
    observerCallbackCount++;
    observerOwnerRestored = observerOwnerRestored && currentOwner === primaryOwner;
    onCleanup(() => observerCleanupCount++);
  }});
  createIntersectionObserver("#observed", () => {{
    observerCallbackCount++;
    observerOwnerRestored = observerOwnerRestored && currentOwner === primaryOwner;
    onCleanup(() => observerCleanupCount++);
  }});
  createMutationObserver("#observed", () => {{
    observerCallbackCount++;
    observerOwnerRestored = observerOwnerRestored && currentOwner === primaryOwner;
    onCleanup(() => observerCleanupCount++);
  }});
  const [width, height] = windowSize();
  const [scrollX, scrollY] = windowScroll();
  readWindowSize = () => [width(), height()];
  readWindowScroll = () => [scrollX(), scrollY()];
  broadcastSubscribe("owner-test", () => {{
    broadcastCallbackCount++;
    broadcastOwnerRestored = currentOwner === primaryOwner;
    onCleanup(() => observerCleanupCount++);
  }});
  channel = __get_or_create_broadcast("owner-test");
  return disposeRoot;
}});
const disposePeer = createRoot((disposeRoot) => {{
  onOnlineChange(() => onCleanup(() => onlineCleanupCount++));
  const [width, height] = windowSize();
  const [scrollX, scrollY] = windowScroll();
  windowSize();
  windowScroll();
  readPeerWindowValues = () => [width(), height(), scrollX(), scrollY()];
  return disposeRoot;
}});
const sharedListenersWhileOwnersActive = window.count("resize") === 1 && window.count("scroll") === 1 && window.count("online") === 1 && window.count("offline") === 1;
window.dispatch("online");
document.dispatch("visibilitychange");
resizeObservers[0].callback([{{ contentRect: {{ width: 7, height: 9 }} }}]);
intersectionObservers[0].callback([{{ isIntersecting: true }}]);
mutationObservers[0].callback([{{ addedNodes: [{{}}], removedNodes: [] }}]);
channel.target.dispatch("message", {{ data: "before-dispose" }});
const observerCallbacksBeforeDispose = observerCallbackCount;
const broadcastCallbacksBeforeDispose = broadcastCallbackCount;
disposeVisibility();
disposeVisibility();
const visibilityAfterManualDispose = document.count("visibilitychange");
window.innerWidth = 1024.9;
window.innerHeight = 768.9;
window.dispatch("resize");
window.scrollX = 35.9;
window.scrollY = 80.9;
window.dispatch("scroll");
const windowValuesUpdated = JSON.stringify(readWindowSize()) === "[1024,768]" && JSON.stringify(readWindowScroll()) === "[35,80]";
dispose();
dispose();
resizeObservers[0].callback([{{ contentRect: {{ width: 8, height: 10 }} }}]);
intersectionObservers[0].callback([{{ isIntersecting: false }}]);
mutationObservers[0].callback([{{ addedNodes: [{{}}], removedNodes: [] }}]);
channel.target.dispatch("message", {{ data: "late" }});
document.dispatch("visibilitychange");
const lateEventsSuppressed = observerCallbackCount === observerCallbacksBeforeDispose && broadcastCallbackCount === broadcastCallbacksBeforeDispose && visibilityCallbackCount === 1;
const listenersAfterFirstOwnerDispose = window.count("resize") + window.count("scroll");
const onlineListenersAfterFirstOwnerDispose = window.count("online") + window.count("offline");
const onlineCleanupAfterFirstOwnerDispose = onlineCleanupCount;
const peerValuesUpdated = JSON.stringify(readPeerWindowValues()) === "[1024,768,35,80]";
disposePeer();
const onlineCleanupAfterLastOwnerDispose = onlineCleanupCount;
console.log(JSON.stringify({{
  visibilityAfterManualDispose,
  visibilityAfterOwnerDispose: document.count("visibilitychange"),
  onlineAfterOwnerDispose: window.count("online"),
  offlineAfterOwnerDispose: window.count("offline"),
  resizeAfterOwnerDispose: window.count("resize"),
  scrollAfterOwnerDispose: window.count("scroll"),
  listenersOutsideOwner,
  sharedListenersWhileOwnersActive,
  windowValuesUpdated,
  peerValuesUpdated,
  listenersAfterFirstOwnerDispose,
  onlineListenersAfterFirstOwnerDispose,
  onlineCleanupAfterFirstOwnerDispose,
  onlineCleanupAfterLastOwnerDispose,
  observerCallbacksBeforeDispose,
  observerOwnerRestored,
  observerCleanupCount,
  lateEventsSuppressed,
  mutationObserverDisconnected: mutationObservers[0].disconnected,
  intersectionObserverDisconnected: intersectionObservers[0].disconnected,
  resizeObserverDisconnected: resizeObservers[0].disconnected,
  broadcastCallbackCount,
  broadcastOwnerRestored,
  broadcastListenersAfterOwnerDispose: channel.target.count("message")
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
            r#"{"visibilityAfterManualDispose":0,"visibilityAfterOwnerDispose":0,"onlineAfterOwnerDispose":0,"offlineAfterOwnerDispose":0,"resizeAfterOwnerDispose":0,"scrollAfterOwnerDispose":0,"listenersOutsideOwner":0,"sharedListenersWhileOwnersActive":true,"windowValuesUpdated":true,"peerValuesUpdated":true,"listenersAfterFirstOwnerDispose":2,"onlineListenersAfterFirstOwnerDispose":2,"onlineCleanupAfterFirstOwnerDispose":1,"onlineCleanupAfterLastOwnerDispose":2,"observerCallbacksBeforeDispose":3,"observerOwnerRestored":true,"observerCleanupCount":4,"lateEventsSuppressed":true,"mutationObserverDisconnected":true,"intersectionObserverDisconnected":true,"resizeObserverDisconnected":true,"broadcastCallbackCount":1,"broadcastOwnerRestored":true,"broadcastListenersAfterOwnerDispose":0}"#
        );
    }

    #[test]
    fn owner_disposal_closes_web_sockets_and_terminates_workers() {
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
            r##"const window = {{ location: {{ hash: "", pathname: "/", protocol: "http:" }}, history: {{ pushState() {{}} }}, addEventListener() {{}}, removeEventListener() {{}} }};
const sockets = [];
class WebSocket {{
  static OPEN = 1;
  constructor(url) {{ this.url = url; this.readyState = 1; this.closed = false; sockets.push(this); }}
  close() {{ this.closed = true; this.readyState = 3; }}
  send() {{}}
}}
const workerInstances = [];
class Worker {{
  static failCreation = false;
  constructor(url) {{ if (Worker.failCreation) throw new Error("worker unavailable"); this.url = url; this.terminated = false; this.postCount = 0; workerInstances.push(this); }}
  postMessage(payload) {{ this.payload = payload; this.postCount++; }}
  terminate() {{ this.terminated = true; }}
}}
{WEB_RUNTIME_PREAMBLE}
let sendToWorker;
const disposeResources = createRoot((disposeRoot) => {{
  createWebSocket("wss://example.test", () => {{}});
  sendToWorker = createWorker("worker.js", () => {{}});
  return disposeRoot;
}});
disposeResources();
disposeResources();
sendToWorker("after-dispose");
let resolvePoolDisposal;
const poolDisposal = createRoot((disposeRoot) => {{
  const runTask = createWorkerPool("pool-worker.js", 2);
  const taskResults = [runTask("active-1"), runTask("active-2"), runTask("queued")]
    .map((promise) => promise.then(() => "fulfilled", () => "rejected"));
  resolvePoolDisposal = async () => {{
    disposeRoot();
    return Promise.all(taskResults);
  }};
  return disposeRoot;
}});
const poolResults = await resolvePoolDisposal();
poolDisposal();
Worker.failCreation = true;
const unavailablePool = createWorkerPool("unavailable-worker.js", 1);
const unavailablePoolRejected = await unavailablePool("unavailable")
  .then(() => false, () => true);
console.log(JSON.stringify({{
  socketsClosed: sockets.every((socket) => socket.closed),
  workerTerminated: workerInstances[0].terminated,
  workerPostCountAfterDisposal: workerInstances[0].postCount,
  poolWorkersTerminated: workerInstances.slice(1).every((worker) => worker.terminated),
  poolWorkerCount: workerInstances.length - 1,
  poolTaskResults: poolResults,
  unavailablePoolRejected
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
            r#"{"socketsClosed":true,"workerTerminated":true,"workerPostCountAfterDisposal":0,"poolWorkersTerminated":true,"poolWorkerCount":2,"poolTaskResults":["rejected","rejected","rejected"],"unavailablePoolRejected":true}"#
        );
    }

    #[test]
    fn owner_disposal_cancels_worker_queues_and_suppresses_late_socket_callbacks() {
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
            r##"const window = {{ location: {{ hash: "", pathname: "/", protocol: "http:" }}, history: {{ pushState() {{}} }}, addEventListener() {{}}, removeEventListener() {{}} }};
const sockets = [];
class WebSocket {{
  static OPEN = 1;
  constructor(url) {{ this.url = url; this.readyState = 1; this.closed = false; this.sendCount = 0; sockets.push(this); }}
  close() {{ this.closed = true; this.readyState = 3; }}
  send() {{ this.sendCount++; }}
}}
const workers = [];
class Worker {{
  constructor(url) {{ this.url = url; this.terminated = false; workers.push(this); }}
  postMessage(payload) {{ this.payload = payload; }}
  terminate() {{ this.terminated = true; }}
}}
const broadcastChannels = [];
class BroadcastChannel {{
  constructor(name) {{ this.name = name; this.closed = false; this.postCount = 0; broadcastChannels.push(this); }}
  postMessage() {{ this.postCount++; }}
  close() {{ this.closed = true; }}
}}
const sharedWorkers = [];
class SharedWorker {{
  constructor(url) {{
    this.url = url;
    this.port = {{
      closed: false,
      postCount: 0,
      start() {{}},
      close() {{ this.closed = true; }},
      postMessage() {{ this.postCount++; }}
    }};
    sharedWorkers.push(this);
  }}
}}
{WEB_RUNTIME_PREAMBLE}
let socketOwner;
let socket;
let send;
let sendBroadcast;
let sendShared;
let broadcastChannel;
let sharedWorker;
let callbackCount = 0;
let callbackOwnerRestored = false;
let cleanupCount = 0;
let broadcastCallbackCount = 0;
let broadcastOwnerRestored = false;
let sharedCallbackCount = 0;
let sharedOwnerRestored = false;
const disposeSocket = createRoot((disposeRoot) => {{
  socketOwner = currentOwner;
  send = createWebSocketClient("wss://example.test", () => {{}}, () => {{
    callbackCount++;
    callbackOwnerRestored = currentOwner === socketOwner;
    onCleanup(() => cleanupCount++);
  }}, () => {{}});
  socket = sockets[0];
  sendBroadcast = createBroadcastChannel("owner-channel", () => {{
    broadcastCallbackCount++;
    broadcastOwnerRestored = currentOwner === socketOwner;
  }});
  broadcastChannel = broadcastChannels[0];
  sendShared = createSharedWorker("shared-worker.js", () => {{
    sharedCallbackCount++;
    sharedOwnerRestored = currentOwner === socketOwner;
  }});
  sharedWorker = sharedWorkers[0];
  socket.onmessage({{ data: "before-dispose" }});
  broadcastChannel.onmessage({{ data: "before-dispose" }});
  sharedWorker.port.onmessage({{ data: "before-dispose" }});
  return disposeRoot;
}});
const callbackBeforeDispose = callbackCount;
const broadcastCallbacksBeforeDispose = broadcastCallbackCount;
const sharedCallbacksBeforeDispose = sharedCallbackCount;
disposeSocket();
socket.onmessage({{ data: "late" }});
send("after-dispose");
broadcastChannel.onmessage({{ data: "late" }});
sharedWorker.port.onmessage({{ data: "late" }});
sendBroadcast("after-dispose");
sendShared("after-dispose");

let disposeQueue;
let queueRunner;
const queueRoot = createRoot((disposeRoot) => {{
  queueRunner = createWorkerTaskQueue("queue-worker.js", 1);
  const results = [queueRunner("active"), queueRunner("queued")]
    .map((promise) => promise.then(() => "fulfilled", () => "rejected"));
  disposeQueue = async () => {{
    disposeRoot();
    return Promise.all(results);
  }};
  return disposeRoot;
}});
const queueResults = await disposeQueue();
queueRoot();
const rejectedAfterQueueDispose = await queueRunner("late")
  .then(() => false, () => true);
console.log(JSON.stringify({{
  callbackBeforeDispose,
  callbackAfterLateEvent: callbackCount,
  callbackOwnerRestored,
  cleanupCount,
  socketClosed: socket.closed,
  socketSendCountAfterDispose: socket.sendCount,
  broadcastCallbacksBeforeDispose,
  broadcastCallbackCount,
  broadcastOwnerRestored,
  broadcastClosed: broadcastChannel.closed,
  broadcastSendCountAfterDispose: broadcastChannel.postCount,
  sharedCallbacksBeforeDispose,
  sharedCallbackCount,
  sharedOwnerRestored,
  sharedPortClosed: sharedWorker.port.closed,
  sharedSendCountAfterDispose: sharedWorker.port.postCount,
  queueResults,
  queueWorkerTerminated: workers[0].terminated,
  rejectedAfterQueueDispose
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
            r#"{"callbackBeforeDispose":1,"callbackAfterLateEvent":1,"callbackOwnerRestored":true,"cleanupCount":1,"socketClosed":true,"socketSendCountAfterDispose":0,"broadcastCallbacksBeforeDispose":1,"broadcastCallbackCount":1,"broadcastOwnerRestored":true,"broadcastClosed":true,"broadcastSendCountAfterDispose":0,"sharedCallbacksBeforeDispose":1,"sharedCallbackCount":1,"sharedOwnerRestored":true,"sharedPortClosed":true,"sharedSendCountAfterDispose":0,"queueResults":["rejected","rejected"],"queueWorkerTerminated":true,"rejectedAfterQueueDispose":true}"#
        );
    }

    #[test]
    fn show_branch_disposal_cleans_component_owner_and_nested_effects() {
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
            r##"function makeNode(nodeType, name, value) {{
  return {{
    nodeType,
    tagName: name,
    nodeValue: value,
    children: [],
    listeners: new Map(),
    parentNode: null,
    style: {{}},
    appendChild(node) {{
      if (node.parentNode) node.parentNode.removeChild(node);
      this.children.push(node);
      node.parentNode = this;
      return node;
    }},
    replaceChild(next, previous) {{
      const index = this.children.indexOf(previous);
      if (index < 0) throw new Error("child not found");
      if (next.parentNode) next.parentNode.removeChild(next);
      this.children[index] = next;
      previous.parentNode = null;
      next.parentNode = this;
      return previous;
    }},
    removeChild(node) {{
      const index = this.children.indexOf(node);
      if (index >= 0) this.children.splice(index, 1);
      node.parentNode = null;
      return node;
    }},
    replaceChildren(...nodes) {{
      for (const node of this.children) node.parentNode = null;
      this.children = [];
      for (const node of nodes) this.appendChild(node);
    }},
    get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.children.map(child => child.textContent).join(""); }}
  }};
}}
const container = makeNode(1, "main");
const document = {{
  querySelector(selector) {{ return selector === "#app" ? container : null; }},
  createElement(name) {{ return makeNode(1, name); }},
  createTextNode(value) {{ return makeNode(3, null, value); }}
}};
{WEB_RUNTIME_PREAMBLE}
const [visible, setVisible] = signal(true);
const [observed, setObserved] = signal(0);
let cleanupCount = 0;
let branchEffectRuns = 0;
const Branch = () => {{
  onCleanup(() => cleanupCount++);
  effect(() => {{ observed(); branchEffectRuns++; }});
  return "active";
}};
mount("#app", Show({{ when: visible, fallback: "hidden" }}, [{{
  tag: Branch,
  props: {{}},
  children: [],
  __isVNode: true
}}]));
const initialText = container.children[0].textContent;
setVisible(false);
const textAfterBranchRemoval = container.children[0].textContent;
setObserved(1);
console.log(JSON.stringify({{
  initialText,
  textAfterBranchRemoval,
  cleanupCount,
  branchEffectRunsAfterRemoval: branchEffectRuns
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
            r#"{"initialText":"active","textAfterBranchRemoval":"hidden","cleanupCount":1,"branchEffectRunsAfterRemoval":1}"#
        );
    }

    #[test]
    fn switch_replacement_disposes_inactive_match_owners() {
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
            r##"function makeNode(nodeType, value) {{
  return {{
    nodeType,
    nodeValue: value,
    children: [],
    parentNode: null,
    style: {{}},
    get childNodes() {{ return this.children; }},
    appendChild(node) {{ this.children.push(node); node.parentNode = this; }},
    replaceChild(next, previous) {{
      const index = this.children.indexOf(previous);
      if (index < 0) throw new Error("child not found");
      this.children[index] = next;
      previous.parentNode = null;
      next.parentNode = this;
    }},
    removeChild(node) {{ this.children.splice(this.children.indexOf(node), 1); node.parentNode = null; }},
    replaceChildren(...nodes) {{
      for (const node of this.children) node.parentNode = null;
      this.children = [];
      for (const node of nodes) this.appendChild(node);
    }},
    get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.children.map(child => child.textContent).join(""); }}
  }};
}}
const container = makeNode(1, null);
const document = {{
  querySelector(selector) {{ return selector === "#switch" ? container : null; }},
  createElement(name) {{ return makeNode(1, name); }},
  createTextNode(value) {{ return makeNode(3, value); }}
}};
{WEB_RUNTIME_PREAMBLE}
const [firstSelected, setFirstSelected] = signal(true);
let firstCleanupCount = 0;
let secondCleanupCount = 0;
const First = () => {{ onCleanup(() => firstCleanupCount++); return "first"; }};
const Second = () => {{ onCleanup(() => secondCleanupCount++); return "second"; }};
const vnode = Switch({{ fallback: "none" }}, [
  Match({{ when: firstSelected }}, [{{ tag: First, props: {{}}, children: [], __isVNode: true }}]),
  Match({{ when: () => !firstSelected() }}, [{{ tag: Second, props: {{}}, children: [], __isVNode: true }}])
]);
const unmount = mount("#switch", vnode);
const firstText = container.children[0].textContent;
setFirstSelected(false);
const secondText = container.children[0].textContent;
const firstDisposedOnSwitch = firstCleanupCount;
unmount();
console.log(JSON.stringify({{
  firstText,
  secondText,
  firstDisposedOnSwitch,
  secondDisposedOnUnmount: secondCleanupCount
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
            r#"{"firstText":"first","secondText":"second","firstDisposedOnSwitch":1,"secondDisposedOnUnmount":1}"#
        );
    }

    #[test]
    fn virtual_window_clamps_scroll_and_numeric_inputs_to_valid_bounds() {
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
            r##"{WEB_RUNTIME_PREAMBLE}
const result = {{
  beyondEnd: calculateVirtualWindow(3, 20, 100, 99999, 1),
  empty: calculateVirtualWindow(0, 20, 100, 99999, 1),
  negative: calculateVirtualWindow(-4, 0, -1, -8, -5),
  fractional: calculateVirtualWindow(10.9, 10.9, 20.9, 34.9, 1.9),
  overflow: calculateVirtualWindow(2147483647, 2147483647, 100, 2147483647, 3),
  nonFinite: calculateVirtualWindow(Infinity, Infinity, Infinity, Infinity, Infinity)
}};
console.log(JSON.stringify(result));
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
            r#"{"beyondEnd":{"startIndex":0,"endIndex":3,"offsetY":0,"totalHeight":60},"empty":{"startIndex":0,"endIndex":0,"offsetY":0,"totalHeight":0},"negative":{"startIndex":0,"endIndex":0,"offsetY":0,"totalHeight":0},"fractional":{"startIndex":2,"endIndex":6,"offsetY":20,"totalHeight":100},"overflow":{"startIndex":0,"endIndex":7,"offsetY":0,"totalHeight":2147483647},"nonFinite":{"startIndex":0,"endIndex":0,"offsetY":0,"totalHeight":0}}"#
        );
    }

    #[test]
    fn virtual_for_renders_only_the_scrolled_keyed_window() {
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
            r##"function makeNode(nodeType, name, value) {{
  return {{
    nodeType, tagName: name, nodeValue: value, children: [], listeners: new Map(), style: {{}}, attributes: {{}}, parentNode: null,
    get childNodes() {{ return this.children; }}, get lastChild() {{ return this.children[this.children.length - 1] || null; }},
    setAttribute(name, value) {{ this.attributes[name] = value; }}, removeAttribute(name) {{ delete this.attributes[name]; }},
    addEventListener(name, callback) {{ this.listeners.set(name, callback); }}, removeEventListener(name, callback) {{ if (this.listeners.get(name) === callback) this.listeners.delete(name); }},
    appendChild(node) {{ if (node.nodeType === 11) {{ for (const nested of [...node.children]) this.appendChild(nested); return node; }} if (node.parentNode) node.parentNode.removeChild(node); this.children.push(node); node.parentNode = this; return node; }},
    insertBefore(node, reference) {{ if (node.parentNode) node.parentNode.removeChild(node); const index = reference ? this.children.indexOf(reference) : this.children.length; this.children.splice(index < 0 ? this.children.length : index, 0, node); node.parentNode = this; return node; }},
    replaceChild(next, previous) {{ const index = this.children.indexOf(previous); if (index < 0) throw new Error("child not found"); if (next.parentNode) next.parentNode.removeChild(next); this.children[index] = next; previous.parentNode = null; next.parentNode = this; return previous; }},
    removeChild(node) {{ const index = this.children.indexOf(node); if (index >= 0) this.children.splice(index, 1); node.parentNode = null; return node; }},
    replaceChildren(...nodes) {{ for (const node of this.children) node.parentNode = null; this.children = []; for (const node of nodes) this.appendChild(node); }}
  }};
}}
const root = makeNode(1, "main");
const document = {{ querySelector(selector) {{ return selector === "#virtual" ? root : null; }}, createElement(name) {{ return makeNode(1, name); }}, createTextNode(value) {{ return makeNode(3, null, value); }}, createDocumentFragment() {{ return makeNode(11, null); }} }};
{WEB_RUNTIME_PREAMBLE}
const records = Array.from({{ length: 10000 }}, (_, id) => ({{ id, label: `Record ${{id}}` }}));
let rendered = 0;
const renderRow = (item, index) => h("div", {{}}, `${{index}}:${{item.label}}`);
let oversizedContentRejected = false;
let excessiveOverscanRejected = false;
try {{ renderToString(VirtualFor({{ each: records, itemHeight: 300000, height: 100, keyBy: "id" }}, [renderRow])); }} catch {{ oversizedContentRejected = true; }}
try {{ renderToString(VirtualFor({{ each: records, itemHeight: 20, height: 100, overscan: 1001, keyBy: "id" }}, [renderRow])); }} catch {{ excessiveOverscanRejected = true; }}
const dispose = mount("#virtual", VirtualFor({{ each: records, itemHeight: 20, height: 100, overscan: 1, keyBy: "id" }}, [(item, index) => {{ rendered++; return renderRow(item, index); }}]));
const viewport = root.children[0];
const initialCount = viewport.children[1].children.length;
viewport.scrollTop = 2000;
viewport.listeners.get("scroll")();
const afterScrollCount = viewport.children[1].children.length;
const slots = viewport.children[1].children;
const firstRow = slots[0].children[0];
const firstScrolledRow = firstRow.children[0].nodeValue;
const topSpacer = viewport.children[0].style.height;
const bottomSpacer = viewport.children[2].style.height;
let arrowPrevented = false;
viewport.listeners.get("keydown")({{ target: viewport, key: "ArrowDown", preventDefault() {{ arrowPrevented = true; }} }});
const arrowScrollTop = viewport.scrollTop;
const arrowFirstRow = viewport.children[1].children[0].children[0].children[0].nodeValue;
let nestedPrevented = false;
viewport.listeners.get("keydown")({{ target: {{}}, key: "End", preventDefault() {{ nestedPrevented = true; }} }});
const nestedKeyIgnored = viewport.scrollTop === arrowScrollTop && !nestedPrevented;
let endPrevented = false;
viewport.listeners.get("keydown")({{ target: viewport, key: "End", preventDefault() {{ endPrevented = true; }} }});
const endScrollTop = viewport.scrollTop;
const endFirstRow = viewport.children[1].children[0].children[0].children[0].nodeValue;
const result = {{ initialCount, afterScrollCount, firstScrolledRow, topSpacer, bottomSpacer, arrowScrollTop, arrowFirstRow, arrowPrevented, nestedKeyIgnored, endScrollTop, endFirstRow, endPrevented, oversizedContentRejected, excessiveOverscanRejected, rendered }};
dispose();
result.listenerRemovedOnDispose = !viewport.listeners.has("scroll");
console.log(JSON.stringify(result));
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
            r#"{"initialCount":7,"afterScrollCount":7,"firstScrolledRow":"99:Record 99","topSpacer":"1980px","bottomSpacer":"197880px","arrowScrollTop":2020,"arrowFirstRow":"100:Record 100","arrowPrevented":true,"nestedKeyIgnored":true,"endScrollTop":199900,"endFirstRow":"9994:Record 9994","endPrevented":true,"oversizedContentRejected":true,"excessiveOverscanRejected":true,"rendered":27,"listenerRemovedOnDispose":true}"#
        );
    }

    #[test]
    fn for_reconciles_keyed_items_and_disposes_removed_item_scopes() {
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
            r##"function makeNode(nodeType, name, value) {{
  return {{
    nodeType,
    tagName: name,
    nodeValue: value,
    children: [],
    listeners: new Map(),
    get childNodes() {{ return this.children; }},
    get firstChild() {{ return this.children[0] || null; }},
    get lastChild() {{ return this.children[this.children.length - 1] || null; }},
    parentNode: null,
    style: {{}},
    value: "",
    selectionStart: 0,
    selectionEnd: 0,
    focus() {{ document.activeElement = this; }},
    setSelectionRange(start, end) {{ this.selectionStart = start; this.selectionEnd = end; }},
    setAttribute() {{}},
    removeAttribute() {{}},
    addEventListener(name, callback) {{ this.listeners.set(name, callback); }},
    removeEventListener(name, callback) {{ if (this.listeners.get(name) === callback) this.listeners.delete(name); }},
    appendChild(node) {{
      if (node.nodeType === 11) {{
        for (const child of [...node.children]) this.appendChild(child);
        return node;
      }}
      if (node.parentNode) node.parentNode.removeChild(node);
      this.children.push(node);
      node.parentNode = this;
      return node;
    }},
    insertBefore(node, reference) {{
      if (node.parentNode) node.parentNode.removeChild(node);
      const index = reference ? this.children.indexOf(reference) : this.children.length;
      this.children.splice(index < 0 ? this.children.length : index, 0, node);
      node.parentNode = this;
      return node;
    }},
    replaceChild(next, previous) {{
      const index = this.children.indexOf(previous);
      if (index < 0) throw new Error("child not found");
      if (next.parentNode) next.parentNode.removeChild(next);
      this.children[index] = next;
      previous.parentNode = null;
      next.parentNode = this;
      return previous;
    }},
    removeChild(node) {{
      const index = this.children.indexOf(node);
      if (index >= 0) this.children.splice(index, 1);
      node.parentNode = null;
      return node;
    }},
    replaceChildren(...nodes) {{
      for (const node of this.children) node.parentNode = null;
      this.children = [];
      for (const node of nodes) this.appendChild(node);
    }}
  }};
}}
const container = makeNode(1, "main");
const document = {{
  activeElement: null,
  querySelector(selector) {{ return selector === "#app" ? container : selector === "#nested" ? nestedContainer : null; }},
  createElement(name) {{ return makeNode(1, name); }},
  createTextNode(value) {{ return makeNode(3, null, value); }},
  createDocumentFragment() {{ return makeNode(11, null); }}
}};
const nestedContainer = makeNode(1, "main");
{WEB_RUNTIME_PREAMBLE}
const first = {{ id: "first", label: "First" }};
const second = {{ id: "second", label: "Second" }};
const [items, setItems] = signal([first, second]);
const disposedItems = [];
let activated = "none";
let currentCallback = () => {{ activated = "old"; }};
const originalConsoleError = console.error;
const runtimeErrors = [];
console.error = (...args) => runtimeErrors.push(args.map(value => value && value.stack ? value.stack : String(value)).join(" "));
const Row = (props) => {{
  const [expanded, setExpanded] = signal(false);
  if (props.item.extraSignal) signal(false);
  onCleanup(() => disposedItems.push(props.item.id));
  return {{
    tag: props.item.rootTag || "input",
    props: {{ value: props.item.reactiveValue ? () => `${{props.item.label}}:${{String(props.index)}}:${{String(expanded())}}` : `${{props.item.label}}:${{String(props.index)}}:${{String(expanded())}}`, onClick: () => {{ setExpanded(value => !value); props.onActivate(props.item.id); }} }},
    children: [],
    __isVNode: true
  }};
}};
const list = For(
  {{ get each() {{ return items(); }}, keyBy: "id", fallback: "empty" }},
  [(item, index) => ({{ tag: Row, props: {{ item, index, onActivate: currentCallback }}, children: [], __isVNode: true }})]
);
const dispose = mount("#app", list);
const wrapper = container.children[0];
const firstSlot = wrapper.children[0];
const secondSlot = wrapper.children[1];
if (!firstSlot) throw new Error(runtimeErrors.join(" | "));
const firstDom = firstSlot.children[0];
firstDom.focus();
firstDom.setSelectionRange(2, 4);
firstDom.listeners.get("click")();
currentCallback = () => {{ activated = "new"; }};
const firstUpdated = {{ id: "first", label: "First Updated" }};
setItems([second, firstUpdated]);
const reorderedSlotsStable = wrapper.children[0] === secondSlot && wrapper.children[1] === firstSlot;
const keyedDomStable = firstSlot.children[0] === firstDom;
const updatedIndexText = firstDom.value;
const focusAndSelectionPreserved = document.activeElement === firstDom && firstDom.selectionStart === 2 && firstDom.selectionEnd === 4;
firstDom.listeners.get("click")();
const updatedEventHandler = activated === "new";
setItems([firstUpdated]);
const retainedSlotStable = wrapper.children[0] === firstSlot && wrapper.children.length === 1;
firstSlot.children[0].focus();
firstSlot.children[0].setSelectionRange(1, 3);
setItems([{{ ...firstUpdated, rootTag: "textarea" }}]);
const changedRoot = firstSlot.children[0];
const changedRootFocusAndSelectionPreserved = changedRoot.tagName === "textarea" && document.activeElement === changedRoot && changedRoot.selectionStart === 1 && changedRoot.selectionEnd === 3;
setItems([{{ ...firstUpdated, reactiveValue: true }}]);
const reactiveRoot = firstSlot.children[0];
setItems([{{ ...firstUpdated, label: "Dynamic Updated", reactiveValue: true }}]);
const dynamicRootUpdated = firstSlot.children[0] !== reactiveRoot && firstSlot.children[0].value === "Dynamic Updated:0:false" && document.activeElement === firstSlot.children[0] && firstSlot.children[0].selectionStart === 1 && firstSlot.children[0].selectionEnd === 3;
const [nestedItems, setNestedItems] = signal([{{ id: "nested-first", label: "Nested first" }}, {{ id: "nested-second", label: "Nested second" }}]);
const NestedRow = (props) => {{
  const [count, setCount] = signal(0);
  return {{ tag: "section", props: {{ class: "nested-row" }}, children: [
    {{ tag: "button", props: {{ onClick: () => setCount(value => value + 1) }}, children: [() => String(count())], __isVNode: true }},
    {{ tag: "span", props: {{}}, children: [props.item.label], __isVNode: true }}
  ], __isVNode: true }};
}};
const nestedList = For({{ get each() {{ return nestedItems(); }}, keyBy: "id" }}, [(item, index) => ({{ tag: NestedRow, props: {{ item, index }}, children: [], __isVNode: true }})]);
const disposeNested = mount("#nested", nestedList);
const nestedFirstSlot = nestedContainer.children[0].children[0];
const nestedSection = nestedFirstSlot.children[0];
const nestedButton = nestedSection.children[0];
nestedButton.listeners.get("click")();
setNestedItems([{{ id: "nested-second", label: "Nested second" }}, {{ id: "nested-first", label: "Nested first updated" }}]);
const nestedStableDom = nestedContainer.children[0].children[1].children[0] === nestedSection && nestedSection.children[0] === nestedButton;
const nestedTextUpdated = nestedSection.children[1].children[0].nodeValue === "Nested first updated";
nestedButton.listeners.get("click")();
const nestedSignalAndHandlerPreserved = nestedButton.children[0].children[0].nodeValue === "2";
disposeNested();
setItems([]);
const fallbackText = wrapper.children[0].nodeValue;
const cleanupBeforeInvalidKeys = [...disposedItems].sort().join(",");
setItems([{{ id: "duplicate", label: "One" }}, {{ id: "duplicate", label: "Two" }}]);
const invalidKeysPreserveFallback = wrapper.children[0].nodeValue === "empty";
setItems([{{ id: "signal-order", label: "Stable", extraSignal: false }}]);
setItems([{{ id: "signal-order", label: "Changed", extraSignal: true }}]);
const signalOrderReported = runtimeErrors.some((message) => message.includes("signal() in the same order"));
dispose();
console.error = originalConsoleError;
console.log(JSON.stringify({{
  reorderedSlotsStable,
  keyedDomStable,
  updatedIndexText,
  focusAndSelectionPreserved,
  updatedEventHandler,
  retainedSlotStable,
  changedRootFocusAndSelectionPreserved,
  dynamicRootUpdated,
  nestedStableDom,
  nestedTextUpdated,
  nestedSignalAndHandlerPreserved,
  fallbackText,
  cleanupBeforeInvalidKeys,
  invalidKeysPreserveFallback,
  invalidKeyReported: runtimeErrors.some((message) => message.includes("must be unique")),
  signalOrderReported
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
            r#"{"reorderedSlotsStable":true,"keyedDomStable":true,"updatedIndexText":"First Updated:1:true","focusAndSelectionPreserved":true,"updatedEventHandler":true,"retainedSlotStable":true,"changedRootFocusAndSelectionPreserved":true,"dynamicRootUpdated":true,"nestedStableDom":true,"nestedTextUpdated":true,"nestedSignalAndHandlerPreserved":true,"fallbackText":"empty","cleanupBeforeInvalidKeys":"first,second","invalidKeysPreserveFallback":true,"invalidKeyReported":true,"signalOrderReported":true}"#
        );
    }

    #[test]
    fn owner_disposal_cancels_frames_and_closes_event_sources_and_animations() {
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
            r##"let nextId = 1;
const frames = new Map();
const idleTasks = new Map();
const canceledFrames = [];
const canceledIdleTasks = [];
const window = {{
  location: {{ hash: "", pathname: "/", protocol: "http:" }},
  requestAnimationFrame(callback) {{ const id = nextId++; frames.set(id, callback); return id; }},
  cancelAnimationFrame(id) {{ frames.delete(id); canceledFrames.push(id); }},
  requestIdleCallback(callback) {{ const id = nextId++; idleTasks.set(id, callback); return id; }},
  cancelIdleCallback(id) {{ idleTasks.delete(id); canceledIdleTasks.push(id); }},
  setTimeout() {{ return nextId++; }},
  clearTimeout() {{}},
  setInterval() {{ return nextId++; }},
  clearInterval() {{}}
}};
const eventSources = [];
class EventSource {{
  constructor(url) {{ this.url = url; this.closed = false; eventSources.push(this); }}
  close() {{ this.closed = true; }}
}}
let animationCancelCount = 0;
const animatedElement = {{
  animate() {{ return {{ cancel() {{ animationCancelCount++; }} }}; }}
}};
const document = {{ querySelector(selector) {{ return selector === "#animated" ? animatedElement : null; }} }};
{WEB_RUNTIME_PREAMBLE}
let firedFrames = 0;
let manualFrame;
let pendingFrame;
let idleId;
const disposeFirst = createRoot((disposeRoot) => {{
  const earlyFrame = requestAnimationFrame(() => {{}});
  cancelAnimationFrame(earlyFrame);
  const firedFrame = requestAnimationFrame(() => firedFrames++);
  pendingFrame = requestAnimationFrame(() => {{}});
  idleId = requestIdleCallback(() => {{}});
  createEventSource("https://example.test/events", () => {{}});
  animateElement("#animated", "[]", "");
  manualFrame = firedFrame;
  return disposeRoot;
}});
const firedCallback = frames.get(manualFrame);
frames.delete(manualFrame);
firedCallback(16);
disposeFirst();
const dispose = createRoot((disposeRoot) => {{
  requestAnimationFrame(() => {{}});
  requestIdleCallback(() => {{}});
  createEventSource("https://example.test/second", () => {{}});
  return disposeRoot;
}});
dispose();
dispose();
console.log(JSON.stringify({{
  firedFrames,
  canceledFrames,
  canceledIdleTasks,
  allEventSourcesClosed: eventSources.every((source) => source.closed),
  animationCancelCount,
  pendingFrame,
  idleId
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
        let result: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
        assert_eq!(result["firedFrames"], 1);
        assert_eq!(result["canceledFrames"], serde_json::json!([1, 3, 5]));
        assert_eq!(result["canceledIdleTasks"], serde_json::json!([4, 6]));
        assert_eq!(result["allEventSourcesClosed"], true);
        assert_eq!(result["animationCancelCount"], 1);
    }

    #[test]
    fn shared_accessibility_region_and_spatial_audio_follow_owner_lifetimes() {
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
            r##"let nextTimerId = 1;
const clearedTimeouts = [];
const window = {{
  location: {{ hash: "", pathname: "/", protocol: "http:" }},
  setTimeout() {{ return nextTimerId++; }},
  clearTimeout(id) {{ clearedTimeouts.push(id); }},
  setInterval() {{ return nextTimerId++; }},
  clearInterval() {{}}
}};
const audioContexts = [];
class AudioContextMock {{
  constructor() {{ this.closed = false; this.destination = {{}}; this.panner = null; audioContexts.push(this); }}
  createMediaElementSource() {{ return {{ connect() {{}} }}; }}
  createPanner() {{
    this.panner = {{ positionX: {{ value: 0 }}, positionY: {{ value: 0 }}, positionZ: {{ value: 0 }}, connect() {{}} }};
    return this.panner;
  }}
  close() {{ this.closed = true; return Promise.resolve(); }}
}}
window.AudioContext = AudioContextMock;
function makeNode() {{
  return {{
    children: [], parentNode: null, style: {{}}, attributes: {{}}, textContent: "",
    setAttribute(key, value) {{ this.attributes[key] = value; }},
    appendChild(node) {{ this.children.push(node); node.parentNode = this; }},
    removeChild(node) {{ this.children.splice(this.children.indexOf(node), 1); node.parentNode = null; }}
  }};
}}
const body = makeNode();
const audioElement = {{}};
const document = {{
  body,
  getElementById(id) {{ return body.children.find((node) => node.id === id) || null; }},
  createElement() {{ return makeNode(); }},
  querySelector(selector) {{ return selector === "#audio" ? audioElement : null; }}
}};
{WEB_RUNTIME_PREAMBLE}
let announceFirst;
let disposeAudioOwner;
const disposeFirst = createRoot((disposeRoot) => {{
  announceFirst = createA11yAnnouncer();
  announceFirst("first announcement", "polite");
  const setPosition = createSpatialAudio("#audio", 1, 2, 3);
  disposeAudioOwner = () => {{
    setPosition(8, 9, 10);
    return audioContexts[0].panner.positionX.value;
  }};
  return disposeRoot;
}});
let announceSecond;
const disposeSecond = createRoot((disposeRoot) => {{
  announceSecond = createA11yAnnouncer();
  announceSecond("second announcement", "assertive");
  return disposeRoot;
}});
disposeFirst();
const regionRetainedAfterFirstDispose = body.children.length === 1;
announceFirst("ignored after disposal", "polite");
const firstAudioContextClosed = audioContexts[0].closed;
const audioSetterInactiveAfterDispose = disposeAudioOwner() === 1;
disposeSecond();
const regionRemovedAfterLastDispose = body.children.length === 0;
announceSecond("ignored after disposal", "polite");
console.log(JSON.stringify({{
  regionRetainedAfterFirstDispose,
  regionRemovedAfterLastDispose,
  firstAudioContextClosed,
  audioSetterInactiveAfterDispose,
  clearedTimeoutCount: clearedTimeouts.length,
  noTimersAfterDisposal: clearedTimeouts.length === 2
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
        let result: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
        assert_eq!(result["regionRetainedAfterFirstDispose"], true);
        assert_eq!(result["regionRemovedAfterLastDispose"], true);
        assert_eq!(result["firstAudioContextClosed"], true);
        assert_eq!(result["audioSetterInactiveAfterDispose"], true);
        assert_eq!(result["noTimersAfterDisposal"], true);
    }

    #[test]
    fn portal_scope_cleans_child_resources_and_external_dom() {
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
            r##"function makeNode(nodeType, name, value) {{
  return {{
    nodeType,
    tagName: name,
    nodeValue: value,
    children: [],
    parentNode: null,
    style: {{}},
    appendChild(node) {{
      if (node.parentNode) node.parentNode.removeChild(node);
      this.children.push(node);
      node.parentNode = this;
      return node;
    }},
    removeChild(node) {{
      const index = this.children.indexOf(node);
      if (index >= 0) this.children.splice(index, 1);
      node.parentNode = null;
      return node;
    }},
    replaceChildren(...nodes) {{
      for (const node of this.children) node.parentNode = null;
      this.children = [];
      for (const node of nodes) this.appendChild(node);
    }},
    get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.children.map(child => child.textContent).join(""); }}
  }};
}}
const app = makeNode(1, "main");
const overlayTarget = makeNode(1, "aside");
const document = {{
  body: overlayTarget,
  querySelector(selector) {{ return selector === "#app" ? app : selector === "#overlay" ? overlayTarget : null; }},
  createElement(name) {{ return makeNode(1, name); }},
  createTextNode(value) {{ return makeNode(3, null, value); }},
  createComment(value) {{ return makeNode(8, null, value); }}
}};
{WEB_RUNTIME_PREAMBLE}
let childCleanupCount = 0;
const PortalChild = () => {{
  onCleanup(() => childCleanupCount++);
  return "portal content";
}};
const unmount = mount("#app", Portal({{ mount: "#overlay" }}, [{{
  tag: PortalChild,
  props: {{}},
  children: [],
  __isVNode: true
}}]));
const portalAttached = overlayTarget.children.length === 1;
const appMarkerRetained = app.children.length === 1;
unmount();
unmount();
console.log(JSON.stringify({{
  portalAttached,
  appMarkerRetained,
  portalRemoved: overlayTarget.children.length === 0,
  appCleared: app.children.length === 0,
  childCleanupCount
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
            r#"{"portalAttached":true,"appMarkerRetained":true,"portalRemoved":true,"appCleared":true,"childCleanupCount":1}"#
        );
    }

    #[test]
    fn show_tracks_getter_props_when_mounting_and_unmounting_portals() {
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
            r##"function makeNode(nodeType, name, value) {{
  return {{
    nodeType,
    tagName: name,
    nodeValue: value,
    children: [],
    parentNode: null,
    style: {{}},
    appendChild(node) {{
      if (node.parentNode) node.parentNode.removeChild(node);
      this.children.push(node);
      node.parentNode = this;
      return node;
    }},
    removeChild(node) {{
      const index = this.children.indexOf(node);
      if (index >= 0) this.children.splice(index, 1);
      node.parentNode = null;
      return node;
    }},
    replaceChild(next, previous) {{
      const index = this.children.indexOf(previous);
      if (index >= 0) {{
        previous.parentNode = null;
        if (next.parentNode) next.parentNode.removeChild(next);
        this.children[index] = next;
        next.parentNode = this;
      }}
      return previous;
    }},
    replaceChildren(...nodes) {{
      for (const node of this.children) node.parentNode = null;
      this.children = [];
      for (const node of nodes) this.appendChild(node);
    }},
    get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.children.map(child => child.textContent).join(""); }}
  }};
}}
const app = makeNode(1, "main");
const overlayTarget = makeNode(1, "aside");
const document = {{
  body: overlayTarget,
  querySelector(selector) {{ return selector === "#app" ? app : selector === "#overlay" ? overlayTarget : null; }},
  createElement(name) {{ return makeNode(1, name); }},
  createTextNode(value) {{ return makeNode(3, null, value); }},
  createComment(value) {{ return makeNode(8, null, value); }}
}};
{WEB_RUNTIME_PREAMBLE}
const [isOpen, setIsOpen] = signal(false);
const unmount = mount("#app", Show({{ get when() {{ return isOpen(); }} }}, [
  Portal({{ mount: "#overlay" }}, ["dialog"])
]));
const initiallyClosed = overlayTarget.children.length === 0;
setIsOpen(true);
const openedOnSignalChange = overlayTarget.children.length === 1;
setIsOpen(false);
const closedOnSignalChange = overlayTarget.children.length === 0;
unmount();
console.log(JSON.stringify({{ initiallyClosed, openedOnSignalChange, closedOnSignalChange }}));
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
            r#"{"initiallyClosed":true,"openedOnSignalChange":true,"closedOnSignalChange":true}"#
        );
    }

    #[test]
    fn route_changes_dispose_previous_component_owners() {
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
            r##"function makeNode(nodeType, name, value) {{
  return {{
    nodeType,
    tagName: name,
    nodeValue: value,
    children: [],
    parentNode: null,
    style: {{}},
    setAttribute() {{}},
    appendChild(node) {{
      if (node.parentNode) node.parentNode.removeChild(node);
      this.children.push(node);
      node.parentNode = this;
      return node;
    }},
    replaceChild(next, previous) {{
      const index = this.children.indexOf(previous);
      if (index < 0) throw new Error("child not found");
      if (next.parentNode) next.parentNode.removeChild(next);
      this.children[index] = next;
      previous.parentNode = null;
      next.parentNode = this;
      return previous;
    }},
    removeChild(node) {{
      const index = this.children.indexOf(node);
      if (index >= 0) this.children.splice(index, 1);
      node.parentNode = null;
      return node;
    }},
    replaceChildren(...nodes) {{
      for (const node of this.children) node.parentNode = null;
      this.children = [];
      for (const node of nodes) this.appendChild(node);
    }},
    get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.children.map(child => child.textContent).join(""); }}
  }};
}}
const app = makeNode(1, "main");
const secondApp = makeNode(1, "main");
const window = {{
  location: {{ hash: "", pathname: "/first", protocol: "http:", search: "" }},
  history: {{ pushState(_state, _title, path) {{ window.location.pathname = path; }} }},
  listeners: new Map(),
  addEventListener(name, callback) {{ this.listeners.set(name, callback); }},
  removeEventListener(name, callback) {{ if (this.listeners.get(name) === callback) this.listeners.delete(name); }}
}};
const document = {{
  querySelector(selector) {{ return selector === "#app" ? app : (selector === "#second" ? secondApp : null); }},
  createElement(name) {{ return makeNode(1, name); }},
  createTextNode(value) {{ return makeNode(3, null, value); }}
}};
{WEB_RUNTIME_PREAMBLE}
let firstCleanupCount = 0;
let secondCleanupCount = 0;
const FirstRoute = () => {{ onCleanup(() => firstCleanupCount++); return h("span", {{}}, "first"); }};
const SecondRoute = () => {{ onCleanup(() => secondCleanupCount++); return h("span", {{}}, "second"); }};
const routeTree = Routes({{}}, [
  Route({{ path: "/first", component: FirstRoute }}, []),
  Route({{ path: "/second", component: SecondRoute }}, [])
]);
const unmount = mount("#app", h(Router, {{}}, routeTree));
const initialRoute = app.textContent;
navigate("/second");
const updatedRoute = app.textContent;
const cleanupAfterNavigation = firstCleanupCount;
const normalizedQueryAndHash = __tyrus_normalize_route_path("/second///?tab=one#details") === "/second";
const malformedParameterIsNoMatch = __tyrus_match_path("/item/:id", "/item/%E0%A4%A") === null;
const listenersBeforeUnmount = Number(window.listeners.has("popstate")) + Number(window.listeners.has("hashchange"));
const secondUnmount = mount("#second", h(Router, {{}}, []));
unmount();
const listenersAfterFirstUnmount = Number(window.listeners.has("popstate")) + Number(window.listeners.has("hashchange"));
secondUnmount();
const listenersAfterLastUnmount = Number(window.listeners.has("popstate")) + Number(window.listeners.has("hashchange"));
console.log(JSON.stringify({{
  initialRoute,
  updatedRoute,
  cleanupAfterNavigation,
  secondCleanupAfterUnmount: secondCleanupCount,
  normalizedQueryAndHash,
  malformedParameterIsNoMatch,
  listenersBeforeUnmount,
  listenersAfterFirstUnmount,
  listenersAfterLastUnmount,
  appCleared: app.children.length === 0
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
            r#"{"initialRoute":"first","updatedRoute":"second","cleanupAfterNavigation":1,"secondCleanupAfterUnmount":1,"normalizedQueryAndHash":true,"malformedParameterIsNoMatch":true,"listenersBeforeUnmount":2,"listenersAfterFirstUnmount":2,"listenersAfterLastUnmount":0,"appCleared":true}"#
        );
    }
}
