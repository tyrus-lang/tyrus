---
title: Lifecycle (onMount & onCleanup)
description: Register lifecycle callbacks and reactive cleanup handlers in tyrus:web.
---

# onMount & onCleanup

`tyrus:web` provides lifecycle primitives designed for fine-grained reactive applications: `onMount` executes once after a component is attached to the DOM, and `onCleanup` runs when a reactive computation re-evaluates or when a component is disposed.

## onMount

`onMount` schedules a callback to run once after the component has mounted in the browser. It is ideal for initializing WebGL/Canvas contexts, setting up browser event listeners, or kicking off initial async data loads.

### Signature

```tyrus
function onMount<T>(fn: () => T): void
```

The callback can be synchronous or `async () => Promise<void>`. If it returns a function, that return function is automatically registered as a cleanup callback.

### Example

```tyrus
import { onMount, signal } from "tyrus:web";

export const Clock = () => {
    let [time, setTime] = signal<string>("Loading...");

    onMount(() => {
        const update = () => {
            setTime(new Date().toLocaleTimeString());
        };
        update();
        const intervalId = setInterval(update, 1000);

        // Returning a cleanup function automatically registers it
        return () => {
            clearInterval(intervalId);
        };
    });

    return (
        <div class="clock-card">
            <span>Current time: {time}</span>
        </div>
    );
};
```

Timers created while a reactive owner is active are canceled automatically when that owner is disposed. This includes timers created inside `onMount` and `effect`; calling `clearInterval` or `clearTimeout` early also removes the timer from its owner's cleanup list, and a timeout releases its ownership as soon as it fires.

DOM event handlers declared with `onClick`, `onInput`, and similar props run with the owner, error boundary, and Suspense context captured when their element was rendered. Event listeners, including `bind:value` and `bind:checked`, are removed when that owner is disposed. A queued event for an already disposed owner is ignored. Resources created synchronously by a handler, such as `deviceOrientation`, therefore follow the component lifecycle without manual cleanup.

```tyrus
import { deviceOrientation, getDeviceHeading, signal } from "tyrus:web";

const Compass = () => {
    const [heading, setHeading] = signal<f64>(getDeviceHeading());

    return (
        <button onClick={() => deviceOrientation((alpha) => setHeading(alpha))}>
            Start compass: {heading()}
        </button>
    );
};
```

Disposers returned by `broadcastSubscribe`, `createIntersectionObserver`, `createResizeObserver`, `createMutationObserver`, `onShortcut`, `deviceOrientation`, `deviceMotion`, `onVisibilityChange`, `onOnlineChange`, `onClickOutside`, `onHover`, and `createInfiniteScroll` are registered with the active owner. Each disposer is idempotent and can be called early; calls made without an active owner must be disposed explicitly by the caller.

`onOnlineChange` shares one `online` listener and one `offline` listener across active subscriptions. Its callbacks run with the owner, error boundary, and Suspense context captured at subscription time, so resources created by a callback are disposed with that owner. Calling it without an active owner returns a manual disposer and keeps the subscription alive until that disposer is called.

```tyrus
import { isOnline, onOnlineChange, signal } from "tyrus:web";

const NetworkStatus = () => {
    const [online, setOnline] = signal<boolean>(isOnline());
    onOnlineChange((nextOnline: boolean): void => {
        setOnline(nextOnline);
    });

    return <p>Network: {online() ? "Online" : "Offline"}</p>;
};
```

`createWebSocket` and `createWebSocketClient` close their connections when the active owner is disposed; their senders become no-ops and late callbacks are ignored. `createWorker` and `createSharedWorker` terminate or close their ports, disable senders, and ignore late messages. `createWorkerPool` terminates every worker, including busy workers, and resolves queued and active tasks with `Err(WebError)` when its owner is disposed. `runWorkerTask` terminates its worker and resolves its pending promise with `Err(WebError)` on owner disposal; `createWorkerTaskQueue` resolves queued and active tasks with `Err(WebError)` and stops dispatching. Worker tasks use `ERR_WEB_WORKER_UNSUPPORTED`, `ERR_WEB_WORKER_CREATE_FAILED`, `ERR_WEB_WORKER_TASK_FAILED`, `ERR_WEB_WORKER_RESULT_SERIALIZE`, `ERR_WEB_WORKER_POOL_UNAVAILABLE`, and `ERR_WEB_WORKER_DISPOSED`. `createBroadcastChannel` closes its channel, disables its sender, and ignores later messages. Calls made without an active owner remain the caller's responsibility.

Each function component rendered by `tyrus:web` runs under a child owner. Effects, resources, and `onCleanup` callbacks created during that component call belong to it. When a reactive branch such as `Show` replaces the component, its owner and nested effects are disposed before the replacement is rendered.

`Show` and `Switch` dispose the active branch whenever its condition changes, then create a fresh owner for the selected branch. Selecting a previously visible branch later creates new component instances and runs their mount callbacks again.

`requestAnimationFrame`, `requestIdleCallback`, `createEventSource`, `animateElement`, `createSpatialAudio`, and `createA11yAnnouncer` also bind their browser resources to the active owner. Completed frame callbacks release their cleanup records; disposal cancels pending callbacks, closes event streams and audio contexts, cancels animations, and disables announcements. The shared accessibility live region is removed only when Tyrus created it and its last owning announcer is disposed.

Messages from `createWebSocket`, `createWebSocketClient`, `createEventSource`, `createWorker`, `createSharedWorker`, `createBroadcastChannel`, `broadcastSubscribe`, and observer callbacks run with the owner, error boundary, and suspense context that created the resource. Disposed owners ignore later messages, and cleanup registered by a message callback belongs to that owner.

## onCleanup

`onCleanup` registers a disposal callback that executes when the enclosing reactive scope (such as an `effect`) re-runs or when the component unmounts.

### Signature

```tyrus
function onCleanup(fn: () => void): void
```

### Example

```tyrus
import { effect, onCleanup, signal } from "tyrus:web";

export const WindowTracker = () => {
    let [width, setWidth] = signal<i32>(0);

    effect(() => {
        const handleResize = () => {
            setWidth(window.innerWidth as i32);
        };
        window.addEventListener("resize", handleResize);

        onCleanup(() => {
            window.removeEventListener("resize", handleResize);
        });
    });

    return (
        <p>Window width: {width}px</p>
    );
};
```

## Timers and Utilities

### Reactive Window Dimensions

`windowSize()` and `windowScroll()` return pairs of reactive `i32` getters. They subscribe only when called inside a live component or `createRoot` owner. All active callers share one `resize` listener and one `scroll` listener, regardless of how many getters or owners are active; disposing an owner removes only its subscriptions, and the browser listener is removed after the last subscriber is disposed. Calls outside an owner return the current snapshot without installing global listeners. Fractional browser measurements are truncated to match the `i32` API.

```tyrus
import { windowScroll, windowSize } from "tyrus:web";

const ViewportInfo = () => {
    const [width, height] = windowSize();
    const [scrollX, scrollY] = windowScroll();

    return (
        <p>Viewport: {width()} x {height()}, scroll: {scrollX()}, {scrollY()}</p>
    );
};
```

`tyrus:web` exports browser timers and page utilities directly:

Browser metadata helpers report values from the available browser APIs. When an API is absent, unknown screen dimensions, memory, processor count, and network measurements use zero; network type uses `unknown`; user agent and language use an empty string; and preferred languages use an empty list. Connectivity and document visibility/focus return `false`. `isLowPowerMode` currently reflects the reduced-motion media preference as a hint and does not detect battery or operating-system power mode. `isWasmSupported` checks the JavaScript runtime's WebAssembly support.

| Function | Signature | Description |
|----------|-----------|-------------|
| `setInterval` | `(fn: () => void, ms: i32) => i32` | Repeatedly calls a function with a fixed time delay between each call. |
| `clearInterval` | `(id: i32) => void` | Cancels a timed, repeating action previously established by `setInterval`. |
| `setTimeout` | `(fn: () => void, ms: i32) => i32` | Sets a timer which executes a function once after the timer expires. |
| `clearTimeout` | `(id: i32) => void` | Cancels a timeout previously established by `setTimeout`. |
| `setTitle` | `(title: string) => void` | Updates the browser document title (`document.title`). |
| `setMeta` | `(name: string, content: string) => void` | Sets or updates a `<meta>` element in the document `<head>`. |
| `getStorageItem` | `(key: string) => string?` | Reads an entry from browser `localStorage`; returns absence when access is unavailable or denied. |
| `setStorageItem` | `(key: string, value: string) => void` | Writes an entry to browser `localStorage`. |
| `removeStorageItem` | `(key: string) => void` | Removes an entry from browser `localStorage`. |
| `clearStorage` | `() => void` | Clears all entries from browser `localStorage`. |
| `getSessionItem` | `(key: string) => string?` | Reads an entry from browser `sessionStorage`. |
| `setSessionItem` | `(key: string, value: string) => void` | Writes an entry to browser `sessionStorage`. |
| `removeSessionItem` | `(key: string) => void` | Removes an entry from browser `sessionStorage`. |
| `clearSession` | `() => void` | Clears all entries from browser `sessionStorage`. |
| `getCookie` | `(name: string) => string?` | Reads percent-encoded cookie names and values from `document.cookie`; malformed value escapes return absence. |
| `setCookie` | `(name: string, value: string) => void` | Writes a cookie to `document.cookie`. |
| `removeCookie` | `(name: string) => void` | Deletes a cookie by setting its expiration in the past. |
| `clipboardWriteText` | `(text: string) => Promise<Result<void, WebError>>` | Writes text asynchronously to the system clipboard and returns structured browser errors. |
| `clipboardReadText` | `() => Promise<Result<string, WebError>>` | Reads text asynchronously from the system clipboard and returns structured browser errors. |
| `requestAnimationFrame` | `(fn: () => void) => i32` | Enqueues a callback before the next browser repaint. |
| `cancelAnimationFrame` | `(id: i32) => void` | Cancels an animation frame request previously scheduled. |
| `performanceNow` | `() => f64` | Returns a high-resolution timestamp in milliseconds. |
| `scrollTo` | `(x: i32, y: i32) => void` | Scrolls the window to a particular set of coordinates. |
| `scrollBy` | `(x: i32, y: i32) => void` | Scrolls the document in the window by the given amount. |
| `isOnline` | `() => boolean` | Returns true if the browser has network connectivity. |
| `vibrate` | `(durationMs: i32) => boolean` | Pulses the vibration hardware on the device if supported. |
| `prefersColorScheme` | `() => string` | Returns `"dark"` or `"light"` matching the OS color scheme preference. |
| `prefersReducedMotion` | `() => boolean` | Returns true if the user requested reduced motion effects. |
| `setCssVariable` | `(name: string, value: string) => void` | Sets a custom CSS property on the document root element. |
| `getCssVariable` | `(name: string) => string` | Reads the computed value of a custom CSS property. |
| `requestFullscreen` | `() => Promise<Result<void, WebError>>` | Requests fullscreen mode and reports unsupported API, insecure context, cancellation, or browser failures. |
| `exitFullscreen` | `() => Promise<Result<void, WebError>>` | Exits fullscreen mode and reports unsupported API or browser failures. |
| `isFullscreen` | `() => boolean` | Returns true if the document is currently in fullscreen mode. |
| `requestIdleCallback` | `(fn: () => void) => i32` | Queues a low-priority task to run during browser idle periods. |
| `cancelIdleCallback` | `(id: i32) => void` | Cancels an idle callback previously scheduled. |
| `speak` | `(text: string) => void` | Synthesizes speech from text using the Web Speech Synthesis API. |
| `cancelSpeech` | `() => void` | Cancels any active speech synthesis utterances in progress. |
| `share` | `(title: string, text: string, url: string) => Promise<Result<void, WebError>>` | Invokes native sharing and returns structured unsupported, insecure-context, cancellation, permission, or browser errors. |
| `canShare` | `() => boolean` | Returns true if the device supports native content sharing. |
| `requestNotificationPermission` | `() => Promise<Result<string, WebError>>` | Requests permission from the user to display system notifications and reports browser failures with stable error codes. |
| `showNotification` | `(title: string, body: string) => void` | Displays a native operating system notification. |
| `setAppBadge` | `(count: i32) => Promise<Result<void, WebError>>` | Sets the app icon badge or returns structured support, security, and browser errors. |
| `clearAppBadge` | `() => Promise<Result<void, WebError>>` | Clears the app icon badge or returns structured support, security, and browser errors. |
| `windowWidth` | `() => i32` | Returns the inner width of the browser window in pixels. |
| `windowHeight` | `() => i32` | Returns the inner height of the browser window in pixels. |
| `windowScrollX` | `() => i32` | Returns the current horizontal scroll coordinate of the window. |
| `windowScrollY` | `() => i32` | Returns the current vertical scroll coordinate of the window. |
| `getCurrentPosition` | `() => Promise<Result<GeoPosition, WebError>>` | Retrieves the current geographic position or returns a structured browser error. |
| `getBattery` | `() => Promise<Result<BatteryInfo, WebError>>` | Returns device battery status or a structured unsupported/read error. |
| `requestWakeLock` | `() => Promise<Result<boolean, WebError>>` | Requests a screen wake lock and reports unsupported, insecure-context, denied, or aborted requests. |
| `releaseWakeLock` | `() => Promise<Result<void, WebError>>` | Releases an active screen wake lock and reports release failures. |
| `broadcastPost` | `(channel: string, message: string) => void` | Broadcasts a message to all tabs on a BroadcastChannel. |
| `broadcastSubscribe` | `(channel: string, handler: (message: string) => void) => () => void` | Subscribes to broadcast channel messages with auto-cleanup. |
| `registerServiceWorker` | `(scriptUrl: string) => Promise<Result<void, WebError>>` | Registers a Service Worker script or returns a structured browser error; offline request handling depends on the worker implementation. |
| `unregisterServiceWorker` | `() => Promise<Result<boolean, WebError>>` | Unregisters the active Service Worker registration and reports lookup or unregister failures. |
| `announce` | `(message: string) => void` | Injects an accessible message into an ARIA live region. |
| `createIntersectionObserver` | `(selector: string, callback: (isIntersecting: boolean) => void) => () => void` | Observes element visibility within the viewport. |
| `createResizeObserver` | `(selector: string, callback: (width: i32, height: i32) => void) => () => void` | Observes element bounding box dimensional changes. |
| `getScreenInfo` | `() => ScreenInfo` | Returns screen physical dimensions and color depth. |
| `getNetworkInfo` | `() => NetworkInfo` | Returns network connection speed, effective type, and metrics. |
| `getUserAgent` | `() => string` | Returns the browser user agent identification string. |
| `getLanguage` | `() => string` | Returns the preferred language of the browser user. |
| `isDocumentVisible` | `() => boolean` | Returns true if the page document is currently visible. |
| `isDocumentFocused` | `() => boolean` | Returns true if the document currently has window focus. |
| `historyBack` | `() => void` | Navigates back one step in the browser session history. |
| `historyForward` | `() => void` | Navigates forward one step in the browser session history. |
| `historyGo` | `(delta: i32) => void` | Moves relative steps in the browser session history. |
| `reloadPage` | `() => void` | Reloads the current document from the browser. |
| `focus` | `(selector: string) => void` | Focuses the first element matching the CSS selector. |
| `blur` | `(selector: string) => void` | Blurs the first element matching the CSS selector. |
| `downloadFile` | `(filename: string, content: string, mimeType?: string) => void` | Triggers a virtual browser download for client-generated content. |
| `printPage` | `() => void` | Opens the browser native print dialog. |
| `beep` | `(freq?: f64, durationMs?: f64) => void` | Synthesizes an audio tone using the Web Audio API. |
| `onShortcut` | `(keyCombo: string, handler: () => void) => () => void` | Registers a keyboard shortcut with automatic cleanup. |
| `idbSet` | `(key: string, value: string) => Promise<Result<boolean, WebError>>` | Stores a string key-value pair in the shared `tyrus_storage_db/keyval` store and returns structured errors on failure. |
| `idbGet` | `(key: string) => Promise<Result<string, WebError>>` | Retrieves a value from the shared `tyrus_storage_db/keyval` store; a missing key resolves to an empty string. |
| `idbDelete` | `(key: string) => Promise<Result<boolean, WebError>>` | Deletes an entry from the shared `tyrus_storage_db/keyval` store and returns structured errors on failure. |
| `idbClear` | `() => Promise<Result<boolean, WebError>>` | Clears the shared `tyrus_storage_db/keyval` store and returns structured errors on failure. |
| `watchPosition` | `(callback: (pos: GeoPosition) => void) => i32` | Continuously monitors the device geographic position. |
| `clearWatch` | `(watchId: i32) => void` | Cancels a geographic location watch action. |
| `createWebSocket` | `(url: string, onMessage: (msg: string) => void) => (data: string) => void` | Opens a WebSocket connection and returns a message sender function. |
| `createEventSource` | `(url: string, onMessage: (msg: string) => void) => () => void` | Establishes a Server-Sent Events (SSE) connection and returns a close callback. |
| `createWorker` | `(scriptUrl: string, onMessage: (msg: string) => void) => (data: string) => void` | Spawns a dedicated Web Worker thread and returns a postMessage sender. |
| `createMutationObserver` | `(selector: string, callback: () => void) => () => void` | Observes DOM tree mutations on elements matching selector and returns cleanup callback. |
| `getUserMedia` | `(video: boolean, audio: boolean) => Promise<Result<boolean, WebError>>` | Requests camera/microphone permission, stops every acquired track, and returns structured support, security, permission, cancellation, and request errors. |
| `getDisplayMedia` | `() => Promise<Result<boolean, WebError>>` | Prompts the user to select a display surface, stops every acquired track, and returns structured support, security, permission, cancellation, and request errors. |
| `cachePut` | `(cacheName: string, url: string, content: string) => Promise<Result<boolean, WebError>>` | Stores text in Cache Storage and returns structured support, security, and write errors. |
| `cacheMatch` | `(cacheName: string, url: string) => Promise<Result<string, WebError>>` | Reads text from Cache Storage; a missing entry resolves to an empty string and browser failures are structured. |
| `cacheDelete` | `(cacheName: string, url: string) => Promise<Result<boolean, WebError>>` | Deletes a Cache Storage entry; a missing entry resolves to `false` and browser failures are structured. |
| `createContext` | `<T>(defaultValue: T) => [() => T, (value: T) => void]` | Creates a reactive value getter and setter backed by a signal. It does not provide tree-scoped providers or consumers. |
| `createStore` | `<T>(initialValue: T) => [T, (value: T) => void]` | Creates a reactive proxy for an object or array. Nested reads are tracked, and nested mutations notify active computations; the setter applies a shallow update. |
| `windowSize` | `() => [() => i32, () => i32]` | Returns reactive getters for window innerWidth and innerHeight. |
| `windowScroll` | `() => [() => i32, () => i32]` | Returns reactive getters for window scrollX and scrollY. |
| `inViewport` | `(selector: string) => () => boolean` | Returns a reactive signal indicating whether element is visible in viewport. |
| `scrollIntoView` | `(selector: string, smooth?: boolean) => void` | Scrolls the matched element into view. |
| `cryptoRandomUUID` | `() => string` | Generates a cryptographically secure v4 UUID string. |
| `queryPermission` | `(name: string) => Promise<Result<string, WebError>>` | Queries a browser permission and distinguishes a permission state from unsupported APIs and query failures. |
| `deviceOrientation` | `(callback: (alpha: f64, beta: f64, gamma: f64) => void) => () => void` | Listens to device orientation changes with automatic disposal. |
| `deviceMotion` | `(callback: (accelX: f64, accelY: f64, accelZ: f64) => void) => () => void` | Listens to device motion telemetry with automatic disposal. |
| `getSearchParam` | `(name: string) => string?` | Reads a URL query parameter from current location. |
| `setSearchParam` | `(name: string, value: string) => void` | Sets a URL query parameter without full page reload. |
| `getHash` | `() => string` | Returns the current URL fragment hash. |
| `setHash` | `(hash: string) => void` | Sets the current URL fragment hash. |
| `measureText` | `(text: string, font: string) => f64` | Measures text width in pixels using canvas rendering context. |
| `createSignal` | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Canonical alias for signal state constructor. |
| `createEffect` | `(fn: () => void) => void` | Canonical alias for effect reactive runner. |
| `createMemo` | `<T>(fn: () => T) => Signal<T>` | Canonical alias for computed derived signal. |
| `fetchText` | `(url: string, signal?: unknown) => Promise<Result<string, WebError>>` | Performs an HTTP GET request and resolves with response text or a structured request error. |
| `putJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Performs an HTTP PUT request with JSON payload. |
| `patchJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Performs an HTTP PATCH request with JSON payload. |
| `deleteJson` | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Performs an HTTP DELETE request and parses JSON response. |
| `base64Encode` | `(raw: string) => string` | Encodes a string's UTF-8 bytes as Base64; returns an empty string if encoding is unavailable or fails. |
| `base64Decode` | `(encoded: string) => string` | Decodes Base64 bytes as UTF-8; returns an empty string for invalid input or unavailable decoding APIs. |
| `encodeUri` | `(str: string) => string` | Encodes URI component replacing special characters with hex escapes. |
| `decodeUri` | `(str: string) => string` | Decodes encoded URI component back to normal string. |
| `createBlobUrl` | `(content: string, mimeType?: string) => string` | Creates a unique blob URL representing the string content. |
| `revokeBlobUrl` | `(url: string) => void` | Releases an existing blob object URL. |
| `onVisibilityChange` | `(callback: (visible: boolean) => void) => () => void` | Listens to page visibility state changes with cleanup. |
| `onOnlineChange` | `(callback: (online: boolean) => void) => () => void` | Listens to browser online/offline connectivity changes with cleanup. |
| `canvasToDataUrl` | `(selector: string, mimeType?: string) => string` | Exports canvas element content as a base64 data URL. |
| `getSelectionText` | `() => string` | Returns currently selected text in the document. |
| `clearSelection` | `() => void` | Clears active text selections in the window. |
| `resetForm` | `(selector: string) => void` | Resets form elements matched by the selector. |
| `getHardwareConcurrency` | `() => i32` | Returns the number of logical processor cores available to the browser. |
| `getDeviceMemory` | `() => f64` | Returns approximate device RAM capacity in gigabytes. |
| `supportsCss` | `(property: string, value: string) => boolean` | Checks whether the browser supports a specific CSS property and value pair. |
| `getStorageEstimate` | `() => Promise<Result<StorageEstimate, WebError>>` | Retrieves quota and usage via StorageManager and reports unsupported browsers, insecure contexts, and operation failures as `WebError`. |
| `isStoragePersisted` | `() => Promise<Result<boolean, WebError>>` | Checks whether persistent storage permission has been granted. |
| `requestStoragePersistence` | `() => Promise<Result<boolean, WebError>>` | Requests persistent storage permission to prevent automatic browser eviction. |
| `getElementRect` | `(selector: string) => DomRect` | Computes element layout geometry coordinates and dimensions via getBoundingClientRect. |
| `animateElement` | `(selector: string, keyframesJson: string, optionsJson?: string) => () => void` | Runs hardware-accelerated element animations with cancellation handle. |
| `getSpeechVoices` | `() => string[]` | Enumerates voice synthesis profiles supported by the browser engine. |
| `getScreenOrientation` | `() => string` | Returns current screen orientation type string (for example landscape-primary). |
| `lockScreenOrientation` | `(orientation: string) => Promise<Result<boolean, WebError>>` | Locks the display orientation or returns a structured error for unsupported browsers, insecure contexts, invalid orientation values, or ineligible browsing contexts. |
| `unlockScreenOrientation` | `() => void` | Releases display orientation locks. |
| `copyToClipboard` | `(text: string) => Promise<Result<boolean, WebError>>` | Writes string data to the system clipboard via Async Clipboard API and returns a structured success or failure. |
| `readFromClipboard` | `() => Promise<Result<string, WebError>>` | Reads plain text from the system clipboard via Async Clipboard API and returns a structured success or failure. |
| `watch` | `<T>(accessor: () => T, callback: (current: T, prev: T) => void) => () => void` | Observes a reactive computation and fires a callback with previous and current values. |
| `createPrevious` | `<T>(accessor: () => T) => () => T?` | Creates a reactive accessor returning the previous value of a signal or computation. |

Storage Manager operations and screen orientation locks distinguish unsupported APIs, insecure contexts, and browser operation failures with stable `WebError.code` values: `ERR_WEB_STORAGE_SECURE_CONTEXT`, `ERR_WEB_STORAGE_ESTIMATE_UNSUPPORTED`, `ERR_WEB_STORAGE_ESTIMATE_FAILED`, `ERR_WEB_STORAGE_PERSISTENCE_UNSUPPORTED`, `ERR_WEB_STORAGE_PERSISTENCE_STATUS_FAILED`, `ERR_WEB_STORAGE_PERSISTENCE_REQUEST_FAILED`, `ERR_WEB_ORIENTATION_SECURE_CONTEXT`, `ERR_WEB_ORIENTATION_UNSUPPORTED`, `ERR_WEB_ORIENTATION_NOT_ALLOWED`, `ERR_WEB_ORIENTATION_INVALID`, and `ERR_WEB_ORIENTATION_LOCK_FAILED`. `requestStoragePersistence()` returns `Ok(false)` when the browser declines persistence; orientation locking should be called from an eligible browsing context and may require a user gesture or fullscreen mode. `createScreenOrientationLock` follows the same result contract as `lockScreenOrientation`.
| `addClass` | `(selector: string, className: string) => void` | Adds a CSS class name to the element matching the selector. |
| `removeClass` | `(selector: string, className: string) => void` | Removes a CSS class name from the element matching the selector. |
| `toggleClass` | `(selector: string, className: string) => boolean` | Toggles a CSS class on the element matching selector and returns presence. |
| `hasClass` | `(selector: string, className: string) => boolean` | Checks whether the element matching selector contains a given class name. |
| `getElementText` | `(selector: string) => string` | Returns textContent of the first element matching selector. |
| `setElementText` | `(selector: string, text: string) => void` | Updates textContent of the first element matching selector. |
| `getElementValue` | `(selector: string) => string` | Reads current input or textarea value of the element matching selector. |
| `setElementValue` | `(selector: string, value: string) => void` | Updates current input or textarea value of the element matching selector. |
| `getElementAttribute` | `(selector: string, name: string) => string?` | Reads the attribute value of an element matching selector. |
| `setElementAttribute` | `(selector: string, name: string, value: string) => void` | Sets the attribute value of an element matching selector. |
| `removeElementAttribute` | `(selector: string, name: string) => void` | Removes the attribute from an element matching selector. |
| `hasElementAttribute` | `(selector: string, name: string) => boolean` | Checks whether an element matching selector has the given attribute. |
| `getFormData` | `(selector: string) => string` | Returns form entries as JSON, preserving repeated names as arrays and files as metadata objects. |
| `serializeForm` | `(selector: string) => string` | Serializes form fields into a URL-encoded query string and preserves repeated names. |
| `playTone` | `(freq: f64, durationMs: f64, typeName?: string) => void` | Synthesizes an audio oscillator tone through a shared Web Audio analyser and the audio output. |
| `performanceMark` | `(markName: string) => void` | Creates a timestamp mark in the browser performance timeline. |
| `performanceMeasure` | `(measureName: string, startMark?: string, endMark?: string) => f64` | Measures elapsed duration between performance marks in milliseconds. |
| `clearPerformanceMarks` | `(name?: string) => void` | Clears stored performance marks from browser memory. |
| `clearPerformanceMeasures` | `(name?: string) => void` | Clears stored performance measures from browser memory. |
| `calculateVirtualWindow` | `(totalItems: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32, overscan?: i32) => VirtualWindow` | Clamps inputs to integer bounds, keeps the visible range within the item count even when scrollTop exceeds the content, and saturates pixel metrics at i32::MAX. |
| `buildUrl` | `(base: string, paramsJson: string) => string` | Formats a URL string with serialized search query parameters. |
| `matchRoute` | `(pattern: string, path: string) => string?` | Matches a route template pattern against a path and returns parameters as JSON; malformed percent escapes return no match. |
| `setElementStyle` | `(selector: string, property: string, value: string) => void` | Directly modifies inline CSS style property on the matched element. |
| `getElementStyle` | `(selector: string, property: string) => string` | Retrieves computed CSS style property value from the matched element. |
| `insertHtml` | `(selector: string, position: string, html: string) => void` | Inserts HTML markup adjacent to the element matching selector. |
| `removeElement` | `(selector: string) => void` | Removes the element matching selector from the DOM tree. |
| `cryptoDigest` | `(algorithm: string, data: string) => Promise<Result<string, WebError>>` | Computes a cryptographic digest in hexadecimal via Web Crypto API; unsupported contexts and digest failures return structured errors. |
| `cryptoRandomBytes` | `(length: i32) => string` | Generates cryptographically secure random bytes as hex string. |
| `formatNumber` | `(value: f64, locale?: string, currency?: string) => string` | Formats a numeric value with internationalization rules via Intl.NumberFormat. |
| `formatDateTime` | `(epochMs: f64, locale?: string, dateStyle?: string) => string` | Formats a timestamp into localized date and time representation. |
| `formatRelativeTime` | `(value: f64, unit: string, locale?: string) => string` | Formats relative time difference using Intl.RelativeTimeFormat. |
| `getDevicePixelRatio` | `() => f64` | Returns display device pixel ratio resolution multiplier. |
| `isTouchDevice` | `() => boolean` | Detects whether the device hardware supports touchscreen interactions. |
| `idbGetAllKeys` | `() => Promise<Result<string[], WebError>>` | Retrieves all keys from the shared `tyrus_storage_db/keyval` store or returns a structured error. |
| `idbCount` | `() => Promise<Result<i32, WebError>>` | Counts records in the shared `tyrus_storage_db/keyval` store or returns a structured error. |
| `compressString` | `(data: string, format?: string) => Promise<Result<string, WebError>>` | Compresses text using CompressionStream and returns base64; unsupported APIs, formats, and operation failures return structured errors. |
| `decompressString` | `(base64Data: string, format?: string) => Promise<Result<string, WebError>>` | Decompresses base64 text using DecompressionStream; invalid data, unsupported APIs or formats, and operation failures return structured errors. |
| `requestPointerLock` | `(selector: string) => Promise<Result<boolean, WebError>>` | Requests pointer capture lock for mouse interaction; unsupported APIs, invalid selectors, missing elements, or denied user activation return structured errors. |
| `exitPointerLock` | `() => void` | Releases active pointer capture lock. |
| `isPointerLocked` | `() => boolean` | Checks whether pointer lock is currently active on any element. |
| `getGamepadCount` | `() => i32` | Returns count of currently connected hardware gamepads. |
| `scrollToElement` | `(selector: string, behavior?: string) => void` | Scrolls the viewport to bring matched element into view with smooth option. |
| `encodeUriComponent` | `(val: string) => string` | Encodes a URI component escaping all non-alphanumeric URI delimiters. |
| `decodeUriComponent` | `(val: string) => string` | Decodes a previously encoded URI component back to its original characters. |
| `getReferrer` | `() => string` | Returns the URL of the document that linked to the current page. |
| `sleep` | `(ms: i32) => Promise<void>` | Pauses async execution for the specified number of milliseconds. |
| `playAudio` | `(url: string) => Promise<Result<void, WebError>>` | Plays an audio resource directly from a URL via the HTML Audio API; unsupported playback, denied autoplay, invalid URLs, and playback failures return structured errors. `stopAllAudio` and owner disposal stop playback started by this helper. |
| `scrollToTop` | `() => void` | Smoothly scrolls the window to the very top (scrollY: 0). |
| `scrollToBottom` | `() => void` | Smoothly scrolls the window to the very bottom of the document body. |
| `setDocumentFavicon` | `(url: string) => void` | Updates or creates the document icon link in the page head. |
| `getConnectionEffectiveType` | `() => string` | Returns the effective network connection speed (such as 4g, 3g, 2g). |
| `getConnectionSaveData` | `() => boolean` | Checks whether the user has enabled data-saver mode on their network connection. |
| `isWebGlSupported` | `() => boolean` | Checks whether the browser environment supports hardware WebGL rendering. |
| `isWebGpuSupported` | `() => boolean` | Checks whether the browser engine supports next-generation WebGPU graphics. |
| `isWasmSupported` | `() => boolean` | Checks whether WebAssembly execution is natively supported by the runtime. |
| `isServiceWorkerSupported` | `() => boolean` | Checks whether background Service Workers and PWA capabilities are available. |
| `isWebAudioSupported` | `() => boolean` | Checks whether the Web Audio API context is supported. |
| `isIndexedDbSupported` | `() => boolean` | Checks whether the IndexedDB client database system is available. |
| `isLocalStorageSupported` | `() => boolean` | Checks whether persistent localStorage is accessible without security restrictions. |
| `isSessionStorageSupported` | `() => boolean` | Checks whether tab-scoped sessionStorage is accessible. |
| `isNotificationsSupported` | `() => boolean` | Checks whether desktop/mobile push notifications are supported. |
| `isGeolocationSupported` | `() => boolean` | Checks whether device geolocation positioning sensors are available. |
| `onClickOutside` | `(selector: string, handler: () => void) => () => void` | Listens for clicks outside the matched element with cleanup function. |
| `onHover` | `(selector: string, onEnter: () => void, onLeave: () => void) => () => void` | Listens for mouse enter and leave events on the matched element. |
| `createInfiniteScroll` | `(selector: string, onLoadMore: () => void, distance?: i32) => () => void` | Observes container scroll to trigger automated content pagination. |
| `escapeHtml` | `(raw: string) => string` | Escapes special HTML characters to prevent cross-site scripting (XSS). |
| `unescapeHtml` | `(escaped: string) => string` | Decodes one pass of the `amp`, `lt`, `gt`, `quot`, and `#039` entities to text. |
| `stripHtml` | `(html: string) => string` | Removes all HTML tags returning clean plain text content. |
| `truncate` | `(text: string, maxLength: i32, suffix?: string) => string` | Truncates text to at most `maxLength` UTF-16 code units, including the suffix. |
| `slugify` | `(text: string) => string` | Converts text to a lowercase URL-friendly slug and folds common Latin diacritics. |
| `hexToRgb` | `(hex: string) => string` | Converts a valid three- or six-digit hexadecimal color to CSS `rgb`; invalid input returns black. |
| `rgbToHex` | `(r: i32, g: i32, b: i32) => string` | Converts red, green and blue integer components to hex color code. |
| `isDarkColor` | `(hex: string) => boolean` | Computes perceived luminance for a valid three- or six-digit hexadecimal color; invalid input returns `false`. |
| `adjustBrightness` | `(hex: string, percent: i32) => string` | Adjusts brightness of a valid three- or six-digit hexadecimal color; invalid input returns black. |
| `downloadBlob` | `(content: string, filename: string, mimeType?: string) => void` | Triggers client-side browser file download from string content. |
| `setElementStyles` | `(selector: string, stylesJson: string) => void` | Applies multiple CSS styles at once to the element via JSON dictionary. |
| `getElementScroll` | `(selector: string) => string` | Returns container scroll positions as JSON string with x and y coordinates. |
| `setElementScroll` | `(selector: string, x: i32, y: i32, behavior?: string) => void` | Scrolls a specific container element to specified coordinates. |
| `isPictureInPictureSupported` | `() => boolean` | Checks whether Picture-in-Picture video mode is enabled by the browser. |
| `isPictureInPictureActive` | `() => boolean` | Checks whether any video element is currently playing in Picture-in-Picture. |
| `copyElementText` | `(selector: string) => Promise<Result<boolean, WebError>>` | Reads element text content and writes it directly to system clipboard; selector, support, security, permission, and browser failures are returned as `WebError`. |
| `stopAllAudio` | `() => void` | Pauses page audio elements and stops synthesized oscillators and audio resources started by `tyrus:web`. |
| `createSpring` | `(initial: f64, stiffness?: f64, damping?: f64) => [f64, (target: f64) => void]` | Creates a reactive physics spring tracking numerical target value. |
| `createTween` | `(initial: f64, durationMs?: f64, easing?: string) => [f64, (target: f64) => void]` | Creates an eased numeric interpolation signal with configurable easing. |
| `createDraggable` | `(selector: string, onDrag: (x: f64, y: f64) => void) => () => void` | Binds pointer drag listeners and emits relative offset deltas. |
| `createSwipe` | `(selector: string, threshold: f64, onSwipe: (direction: string) => void) => () => void` | Detects touch swipe gestures emitting left, right, up, or down direction. |
| `createFocusTrap` | `(selector: string) => () => void` | Restricts Tab keyboard navigation within modal container with auto-restore. |
| `createFloating` | `(refSelector: string, floatSelector: string, placement?: string) => void` | Positions floating dropdown or tooltip with collision detection. |
| `lockScroll` | `() => void` | Locks document body scrolling compensating for scrollbar width. |
| `unlockScroll` | `() => void` | Restores document body scrolling and original padding. |
| `measureElement` | `(selector: string) => string` | Returns bounding client rectangle dimensions as JSON string. |
| `getAudioFrequencyData` | `(fftSize?: i32) => string` | Returns the first 16 Web Audio analyser frequency bins as JSON; it reads an active microphone meter when present, otherwise the shared synthesized audio analyser. The requested size is normalized to a supported power of two from 32 through 2048; unavailable or invalid analyzer states return `[]`. |
| `getNetworkType` | `() => string` | Returns active network connection type (wifi, cellular, ethernet, unknown). |
| `createHistoryState` | `(key: string, value: string) => void` | Updates or stores key-value pair directly in window history state. |
| `createPinchZoom` | `(selector: string, onScale: (scale: f64) => void) => () => void` | Detects multi-touch pinch gestures and reports relative scale factor. |
| `createHotkeys` | `(combo: string, handler: () => void) => () => void` | Registers global keyboard hotkey shortcut combination with teardown handle. |
| `createFps` | `(onFps: (fps: i32) => void) => () => void` | Measures rendering frame rate and reports active FPS every second. |
| `createIdleTimer` | `(timeoutMs: i32, onIdle: () => void, onActive?: () => void) => () => void` | Triggers idle callback after specified duration of user inactivity. |
| `createLongPress` | `(selector: string, delayMs: i32, onLongPress: () => void) => () => void` | Detects sustained pointer or touch hold gesture on target element. |
| `createPageLeave` | `(onLeave: () => void) => () => void` | Triggers callback when cursor moves outside upper document boundary. |
| `createSound` | `(freq: f64, durationMs: f64, waveType?: string) => void` | Synthesizes custom audio oscillator tone with configurable frequency and waveform. |
| `isPrerender` | `() => boolean` | Checks whether document is currently executing in prerender mode. |
| `getPreferredLanguages` | `() => string[]` | Returns array of user preferred language tags in order of priority. |
| `createSignalHistory` | `<T>(initial: T, capacity?: i32) => [T, (val: T) => void, () => void, () => void, () => boolean, () => boolean]` | Provides native time-travel state tracking with undo and redo for signals. |
| `createTilt` | `(selector: string, maxAngle?: f64) => () => void` | Applies interactive 3D perspective parallax tilt on mouse move with auto-reset. |
| `createRipple` | `(selector: string, color?: string) => () => void` | Spawns dynamic ink ripple animation at the exact pointer contact coordinate. |
| `createAudioOscillator` | `(freq: f64, waveType?: string) => (newFreq: f64) => void` | Generates continuous synthesized audio waveform with real-time frequency control. |
| `prefetchOnHover` | `(selector: string, url: string, delayMs?: i32) => () => void` | Predictively preloads link resources upon pointer hover intent to eliminate navigation lag. |
| `createInteractionTelemetry` | `(componentName: string, onSample: (metricJson: string) => void) => () => void` | Collects Real User Monitoring interaction telemetry and click timing samples. |
| `createCanvasRecorder` | `(canvasSelector: string, mimeType?: string) => (action: string) => Promise<Result<string, WebError>>` | Records HTML5 canvas animation directly into a video stream, returns a download blob URL, and reports setup, state, recording, and encoding failures. The owner stops active tracks on disposal. |
| `createAdaptiveRate` | `(baseIntervalMs: i32, onTick: () => void) => () => void` | Uses 2.5 times the base interval when the battery is below 20% and is not charging; disposal cancels pending work, including an in-flight battery lookup. |
| `isLowPowerMode` | `() => boolean` | Reports the reduced-motion media preference as a hint; it does not detect battery or operating-system power mode. |
| `cryptoHmacSha256` | `(key: string, message: string) => Promise<Result<string, WebError>>` | Generates a SHA-256 HMAC authentication digest in hexadecimal via Web Crypto API; unsupported contexts and signing failures return structured errors. |
| `secureErase` | `(selector: string) => void` | Clears and zeroes sensitive form inputs and passwords from memory and DOM tree. |
| `computeMetrics` | `(numbersJson: string) => string` | Computes statistical metrics (mean, stdDev, min, max, median, p95, p99) in JSON format, ignores non-finite values, and uses nearest-rank percentiles. Invalid or empty input returns `{}`. |
| `createSyncedStore` | `(key: string, initialJson: string, onSync: (data: string) => void) => (data: string) => void` | Initializes from the stored value or `initialJson`, then synchronizes updates through BroadcastChannel with the `storage` event as a fallback; owned listeners and channels are released on disposal. |
| `serializeSignalSnapshot` | `() => string` | Serializes state of all registered reactive signals into portable JSON string. |
| `restoreSignalSnapshot` | `(snapshotJson: string) => void` | Restores values of registered reactive signals from previous JSON snapshot atomically. |
| `createScrollProgress` | `(onProgress: (percent: f64) => void, selector?: string) => () => void` | Continuously calculates scroll progress percentage for reading indicators. |
| `createMachine` | `(configJson: string) => (event: string) => string` | Creates a declarative finite-state machine with signals and transitions. |
| `createForm` | `(initialValuesJson: string) => (action: string, payload?: string) => string` | Reactive form controller with safe values, errors, touched state, validation status, reset, and submission tracking. |
| `createFieldValidator` | `(ruleName: string, param?: string) => (val: string) => string` | Composable client validation rule returning an error message or empty string. |
| `createSortableList` | `(containerSelector: string, onReorder: (from: i32, to: i32) => void) => () => void` | Drag-and-drop sortable list reordering with reorder callback and cleanup. |
| `createKeyframeAnimation` | `(selector: string, keyframesJson: string, optionsJson?: string) => (cmd: string) => void` | Web Animations API (WAAPI) playback controller with play, pause, reverse, and cancel. |
| `createPanZoom` | `(containerSelector: string, optionsJson?: string) => () => void` | Interactive pan and zoom canvas with pointer drag and mouse wheel scaling. |
| `createPeerConnection` | `(configJson: string, onIceCandidate: (c: string) => void, onTrack: (t: string) => void) => (action: string, payload?: string) => Promise<Result<string, WebError>>` | WebRTC peer connection for offers, answers, remote descriptions, ICE candidates, and close; invalid configuration, unsupported APIs, invalid actions, and negotiation failures return structured errors. |
| `getDeviceHeading` | `() => f64` | Returns the latest magnetic compass heading in degrees from 0.0 to 360.0. When called under an active owner, it shares one orientation listener and releases it when the last owner is disposed; outside an owner it returns the current snapshot without subscribing. |
| `calculateGeoDistance` | `(lat1: f64, lon1: f64, lat2: f64, lon2: f64) => f64` | Calculates geodesic distance between two coordinates in meters using the Haversine formula. |
| `createFileDropZone` | `(selector: string, onFiles: (manifestJson: string) => void) => () => void` | Drag-and-drop file upload target extracting file names, sizes, and MIME types. |
| `clipboardWriteBlob` | `(blobData: string, mimeType: string) => Promise<Result<boolean, WebError>>` | Writes rich media or image blobs directly to the system clipboard via Async Clipboard API; unsupported browsers and write failures are returned as `WebError`. |
| `takePhoto` | `(videoSelector: string) => string` | Captures an instantaneous snapshot from a webcam video element into a PNG data URL. |
| `getAudioInputVolume` | `(meterId: string) => f64` | Returns the latest RMS sample for the matching active audio input meter, between 0.0 and 1.0; returns zero before a sample or when no matching meter exists. |
| `createAudioInputMeter` | `(meterId: string, onVolume: (volume: f64) => void, onError?: (errorName: string) => void) => () => void` | Requests microphone access, reports normalized RMS volume samples, and returns a disposer that stops the tracks, animation loop, and AudioContext; reports browser error names including `NotSupportedError`, and should be called from a user gesture in a secure context. |
| `stopAudioInputMeter` | `(meterId: string) => void` | Stops and releases the active microphone meter with this identifier; it is safe to call when no matching meter is active. |
| `isFoldableDevice` | `() => boolean` | Detects dual-screen and foldable devices using CSS screen-spanning media queries. |
| `isHdrSupported` | `() => boolean` | Checks whether the current display hardware supports High Dynamic Range (HDR) content. |
| `getDisplayRefreshRate` | `() => Promise<i32>` | Measures display refresh rate in Hertz via frame sampling and returns `60` when the browser does not provide `requestAnimationFrame`. |
| `resizeImage` | `(dataUrl: string, maxW: i32, maxH: i32, quality?: f64) => Promise<Result<string, WebError>>` | Resizes an image on the client side using HTML5 canvas while preserving aspect ratio, or returns a structured decoding, dimension, canvas, or transform error. |
| `cropImage` | `(dataUrl: string, x: i32, y: i32, w: i32, h: i32) => Promise<Result<string, WebError>>` | Crops a rectangular sub-region of an image client-side into a PNG data URL, or returns a structured decoding, bounds, canvas, or transform error. |
| `getVisualViewportHeight` | `() => f64` | Returns accurate visual viewport height accounting for mobile on-screen keyboards. |
| `isVirtualKeyboardOpen` | `() => boolean` | Detects whether an on-screen mobile virtual keyboard is currently visible. |
| `observeElementSize` | `(selector: string, onResize: (w: f64, h: f64) => void) => () => void` | Observes element dimension changes using the ResizeObserver API with automatic cleanup. |
| `observeElementVisibility` | `(selector: string, onVisibility: (visible: boolean) => void) => () => void` | Observes element viewport intersection changes using IntersectionObserver with teardown. |
| `getMemoryUsageInfo` | `() => string` | Returns JS heap usage metrics (used, total, and heap limit) as a JSON string. |
| `showModalDialog` | `(selector: string) => void` | Opens a native HTML5 dialog element as a modal dialog with backdrop. |
| `closeModalDialog` | `(selector: string) => void` | Closes a native HTML5 dialog element. |
| `isModalDialogOpen` | `(selector: string) => boolean` | Checks whether a native HTML5 dialog element is currently open. |
| `createVirtualList` | `(containerSelector: string, totalCount: i32, itemHeight: i32, onRangeChange: (start: i32, end: i32) => void) => () => void` | Virtualizes large lists rendering only visible window items based on scroll offset. |
| `createLazyImage` | `(selector: string, placeholderUrl?: string) => () => void` | Defer loads images until visible within viewport with optional blurred placeholder. |
| `createSkeleton` | `(selector: string, animationType?: string) => () => void` | Injects shimmer or pulse skeleton loading animation placeholder into element. |
| `runWorkerTask` | `(workerScriptUrl: string, payloadJson: string) => Promise<Result<string, WebError>>` | Dispatches one-off computation to a dedicated Web Worker and returns its JSON result or a structured worker error. |
| `createWorkerPool` | `(workerScriptUrl: string, poolSize?: i32) => (taskPayload: string) => Promise<Result<string, WebError>>` | Manages a round-robin pool of reusable Web Workers; task failures resolve with `Err(WebError)`. |
| `createSpeechRecognizer` | `(lang: string, onResult: (text: string, isFinal: boolean) => void) => (cmd: string) => void` | Controls Web Speech API speech-to-text recognition with start, stop, and abort commands; detaches its result handler and ignores results after its owner is disposed. |
| `speakText` | `(text: string, lang?: string, pitch?: f64, rate?: f64) => void` | Synthesizes voice speech from text string using Web Speech SpeechSynthesis API. |
| `createSpatialAudio` | `(audioSelector: string, x: f64, y: f64, z: f64) => (newX: f64, newY: f64, newZ: f64) => void` | Configures 3D spatialized audio panner positioning sound sources in virtual space. |
| `createBarcodeScanner` | `(videoSelector: string, onDetected: (code: string) => void) => () => void` | Continuously scans QR codes and barcodes from video stream using BarcodeDetector API; ignores detection results that arrive after disposal. |
| `extractDominantColor` | `(dataUrl: string) => Promise<Result<string, WebError>>` | Samples pixel data from image data URL and extracts dominant RGB hex color code. |
| `createGamepad` | `(gamepadIndex?: i32) => () => string` | Polls connected hardware gamepad axis positions and button press states as JSON. |
| `vibrateDevicePattern` | `(patternCsv: string) => boolean` | Triggers complex multi-pulse vibration pattern on supported mobile devices. |
| `createWheelZoom` | `(selector: string, onZoom: (factor: f64) => void) => () => void` | Captures wheel events on target element calculating smoothed zoom delta factor. |
| `createBroadcastChannel` | `(channelName: string, onMessage: (msg: string) => void) => (msg: string) => void` | Establishes cross-tab communication channel broadcasting messages to same-origin contexts. |
| `createSharedWorker` | `(scriptUrl: string, onMessage: (msg: string) => void) => (msg: string) => void` | Connects to shared background worker thread accessible across multiple tabs or windows. |
| `getBatteryStatus` | `() => Promise<Result<string, WebError>>` | Retrieves device battery status as JSON or returns a structured API/read error. |
| `getEffectiveBandwidth` | `() => f64` | Returns estimated network downlink speed in megabits per second (Mbps). |
| `getRoundTripTime` | `() => i32` | Returns estimated network round-trip time latency in milliseconds. |
| `createA11yAnnouncer` | `() => (message: string, politeness?: string) => void` | Creates screen reader accessibility live region announcing dynamic text updates. |
| `trapFocusWithin` | `(selector: string) => () => void` | Traps keyboard focus cycling strictly within modal container with cleanup handle. |
| `createClickRipple` | `(selector: string) => () => void` | Attaches material design ripple click feedback animation to interactive element. |
| `supportsCssSelector` | `(selector: string) => boolean` | Validates whether browser CSS engine natively supports given CSS query selector. |
| `getScrollbarWidth` | `() => f64` | Measures current system scrollbar width in pixels dynamically via off-screen element. |
| `scrollIntoViewSmooth` | `(selector: string, block?: string) => void` | Smoothly scrolls viewport to align target element with top, center, or bottom position. |
| `createScrollSpy` | `(headingsSelector: string, onActive: (activeId: string) => void) => () => void` | Tracks page scroll position highlighting active navigation section heading identifier. |
| `createVirtualScrollWindow` | `(totalCount: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32) => string` | Computes virtual scroll slicing offsets and indexes returning start, end, and heights in JSON. |
| `createMediaQueryList` | `(query: string, onChange: (matches: boolean) => void) => () => void` | Listens to CSS media query matching state with immediate invocation and change teardown. |
| `createEyeDropperPicker` | `() => Promise<Result<string, WebError>>` | Opens the browser EyeDropper tool and returns a color or a structured support, context, cancellation, or operation error. |
| `isEyeDropperAvailable` | `() => boolean` | Checks whether EyeDropper screen color sampling API is natively supported. |
| `createAudioVisualizer` | `(audioSelector: string, canvasSelector: string, mode?: string) => () => void` | Connects Web Audio analyser node to HTML canvas rendering real-time frequency spectrum bars. |
| `captureElementScreenshot` | `(selector: string) => Promise<Result<string, WebError>>` | Renders a target DOM element subtree to a PNG data URL or returns a structured selector, DOM, canvas, dimension-limit, or rendering error; captures are limited to 16,384 pixels per side and 64 megapixels. |
| `keepScreenAwake` | `(enable: boolean) => Promise<Result<boolean, WebError>>` | Requests or releases Screen Wake Lock; unsupported APIs, insecure contexts, and request or release failures return structured errors. |
| `isScreenWakeLockSupported` | `() => boolean` | Checks whether Screen Wake Lock API is supported by host operating system and browser. |
| `sendBeaconData` | `(url: string, payload: string) => boolean` | Asynchronously transmits telemetry or analytics data to server via navigator.sendBeacon. |
| `createSystemNotification` | `(title: string, body?: string, iconUrl?: string) => Promise<Result<boolean, WebError>>` | Displays a desktop notification; denied permission, unsupported APIs, invalid titles, and browser failures return structured errors. |
| `createWebShareTarget` | `(title: string, text?: string, url?: string) => Promise<Result<boolean, WebError>>` | Invokes the native share sheet; unsupported APIs, user cancellation, and browser failures return structured errors. |
| `isWebShareSupported` | `() => boolean` | Checks whether native Web Share API is available in the current browsing environment. |
| `setDocumentCssVariable` | `(name: string, value: string, selector?: string) => void` | Sets CSS custom property value dynamically on root element or specified CSS selector. |
| `createDebounceDispatcher` | `(delayMs: i32, onTrigger: (arg: string) => void) => (arg: string) => void` | Debounces string event dispatching until specified quiet period elapses in milliseconds. |
| `createThrottleDispatcher` | `(intervalMs: i32, onTrigger: (arg: string) => void) => (arg: string) => void` | Throttles string event dispatching ensuring execution at most once every interval milliseconds. |
| `createWebSocketClient` | `(url: string, onOpen: () => void, onMessage: (msg: string) => void, onClose: () => void) => (msg: string) => void` | Manages persistent bidirectional WebSocket connection with lifecycle events and message dispatcher. |
| `isTouchScreenDevice` | `() => boolean` | Detects whether device possesses physical touch input hardware via navigator.maxTouchPoints. |
| `createIndexedDbClient` | `(dbName: string, storeName: string) => (action: string, key?: string, value?: string) => Promise<Result<string, WebError>>` | Asynchronous IndexedDB key-value client; successful reads and mutations return `Ok`, including `Ok("")` for a cache miss, while invalid configuration or actions and browser failures return a structured `Err`; it creates a missing store by upgrading the database version, closes each transaction connection, and retries version conflicts caused by concurrent upgrades. |
| `createPointerLock` | `(selector: string, onMove: (dx: f64, dy: f64) => void) => () => void` | Locks pointer cursor within target element for high-precision 3D and canvas movements. |
| `isPointerLockActive` | `() => boolean` | Checks whether mouse pointer lock is currently active on any document element. |
| `createIdleCallback` | `(onIdle: (timeRemaining: f64) => void, timeoutMs?: i32) => () => void` | Defers low-priority background execution to browser idle periods via requestIdleCallback. |
| `createNetworkBandwidthSampler` | `(onSample: (mbps: f64) => void) => () => void` | Monitors network downlink speed changes in real-time emitting megabits per second estimates. |
| `createUrlSearchParams` | `(queryString: string) => (action: string, key?: string, value?: string) => string` | Manipulates URL query parameters supporting get, set, has, delete, and serialization. |
| `createScrollToOffset` | `(selector: string, top: i32, left?: i32, smooth?: boolean) => void` | Scrolls container or document to exact pixel coordinate with optional smooth animation. |
| `createHighlightSearch` | `(selector: string, term: string, highlightClass?: string) => () => void` | Highlights matching text occurrences within DOM element with automatic teardown cleanup. |
| `createIntersectionObserverRatio` | `(selector: string, onRatio: (ratio: f64) => void) => () => void` | Observes intersection ratio changes on element invoking callback with normalized float visibility. |
| `createClipboardListener` | `(onPaste: (text: string) => void) => () => void` | Listens for global paste events and extracts clipboard text content with cleanup teardown. |
| `createFileDropReader` | `(selector: string, onRead: (fileName: string, content: string) => void) => () => void` | Handles drag-and-drop file operations reading dropped text files asynchronously. |
| `createBeforeUnloadPrompt` | `(message: string, isDirty: () => boolean) => () => void` | Intercepts window beforeunload prompting user confirmation when unsaved changes exist. |
| `isOnlineConnection` | `() => boolean` | Returns boolean indicating whether browser currently has active internet connectivity. |
| `createFontLoader` | `(fontFamily: string, fontUrl: string) => Promise<Result<boolean, WebError>>` | Dynamically loads and registers web font into document fonts collection asynchronously. |
| `isFontAvailable` | `(fontFamily: string) => boolean` | Checks whether specified font family is available and loaded in document font manager. |
| `createCookieStore` | `(cookieName: string) => (action: string, value?: string, maxAgeSecs?: i32) => string` | Provides a scoped cookie accessor with percent-encoded names and values; `has` returns the string `true` or `false`, and malformed stored values return an empty string. |
| `createDomMutationWatcher` | `(selector: string, onMutation: (mutatedCount: i32) => void) => () => void` | Observes DOM child list and attribute mutations on element notifying mutation count. |
| `getDeviceCpuCores` | `() => i32` | Returns the logical processor count from `navigator.hardwareConcurrency`, or `0` when the value is unavailable. |
| `createWorkerTaskQueue` | `(workerUrl: string, concurrency?: i32) => (taskPayload: string) => Promise<Result<string, WebError>>` | Dispatches parallel tasks through Web Workers and reports worker failures with `Result`. |
| `createPageVisibilityTracker` | `(onVisible: () => void, onHidden: () => void) => () => void` | Tracks page visibility changes firing callbacks when tab becomes visible or hidden. |
| `createScreenOrientationLock` | `(orientation: string) => Promise<Result<boolean, WebError>>` | Locks screen display orientation to portrait or landscape or returns a structured browser error. |
| `unlockScreenOrientationLock` | `() => void` | Unlocks screen display orientation returning control to system auto-rotation. |
| `createCssClassToggle` | `(selector: string, className: string, when: boolean) => void` | Conditionally toggles CSS class name on matching DOM element based on boolean condition. |
| `createHoverCard` | `(targetSelector: string, cardSelector: string, delayMs?: i32) => () => void` | Controls popover card visibility on hover with configurable entry and exit delay. |
| `createLongPressListener` | `(selector: string, delayMs: i32, onLongPress: () => void) => () => void` | Detects a sustained mouse or touch press; movement, release, touch cancellation, pointer cancellation, owner disposal, or the returned disposer cancels pending work. A delay of `0` is supported. |
| `createClickAwayListener` | `(targetSelector: string, onClickAway: () => void) => () => void` | Invokes the callback for clicks outside the target and respects composed event paths through open Shadow DOM. |
| `createSessionStorageStore` | `(key: string, initialValue: string) => (action: string, val?: string) => string` | Creates reactive session storage accessor with get, set, delete, and clear actions. |
| `createLocalStorageStore` | `(key: string, initialValue: string) => (action: string, val?: string) => string` | Creates reactive local storage accessor with get, set, delete, and clear actions. |
| `createFpsMeter` | `(onFpsUpdate: (fps: i32) => void) => () => void` | Measures rendering frame rate via requestAnimationFrame emitting frames per second. |
| `createFocusTrapContainer` | `(containerSelector: string) => () => void` | Moves focus into the container, cycles Tab and Shift+Tab through current focusable children, makes an empty container temporarily focusable, restores prior focus on disposal, and removes its listener with the owner. |
| `createSmoothScrollTop` | `(smooth?: boolean) => void` | Scrolls window or main document smoothly or instantly to top offset position. |
| `createSmoothScrollBottom` | `(smooth?: boolean) => void` | Scrolls window or main document smoothly or instantly to bottom offset position. |
| `createDynamicFavicon` | `(emojiOrUrl: string) => void` | Dynamically updates document favicon link with image URL or rendered canvas emoji. |

## Reactive Context and Stores

`createContext` returns a reactive getter and setter for one value. It behaves like a signal pair and does not create a provider/consumer tree. `createStore` accepts a plain object or array and returns a deeply wrapped proxy plus a shallow value updater; nested values that are not plain objects or arrays remain unproxied. Reads inside an active computation subscribe to the store, so assignments and deletions at any nesting level notify that computation. Store tracking currently uses one shared version per store, so a mutation can rerun computations that read unrelated properties of the same store.

```tyrus
import { createContext, createStore, effect } from "tyrus:web";

interface Settings {
    user: { name: string };
}

let [theme, setTheme] = createContext("light");
let [settings] = createStore<Settings>({ user: { name: "Ada" } });

effect((): void => {
    print(theme() + ": " + settings.user.name);
});

setTheme("dark");
settings.user.name = "Grace";
```

## Component Owner Lifetimes

Each rendered function component belongs to the owner of the DOM branch that created it. Replacing or removing a `<Show>`, `<Switch>`, or `<Dynamic>` branch disposes that branch's effects and cleanup callbacks; selecting it again creates a fresh owner and local signal state. A keyed `<For>` keeps the component owner and local signal state for an item with the same key while updating its props and index; removing the key disposes the owner. Unkeyed list positions are treated as item identity and can therefore reuse state by position.

## Structured Browser Operation Results

`getCurrentPosition`, `getBattery`, `requestWakeLock`, `releaseWakeLock`, `registerServiceWorker`, and `unregisterServiceWorker` resolve to `Ok(value)` on success and `Err(WebError)` on failure; recoverable failures do not reject these Promises. `WebError.code` is stable for program logic: geolocation uses `ERR_WEB_GEOLOCATION_UNSUPPORTED`, `ERR_WEB_GEOLOCATION_SECURE_CONTEXT`, `ERR_WEB_GEOLOCATION_PERMISSION_DENIED`, `ERR_WEB_GEOLOCATION_TIMEOUT`, and `ERR_WEB_GEOLOCATION_FAILED`; battery uses `ERR_WEB_BATTERY_UNSUPPORTED` and `ERR_WEB_BATTERY_READ_FAILED`; wake locks use `ERR_WEB_WAKE_LOCK_UNSUPPORTED`, `ERR_WEB_WAKE_LOCK_SECURE_CONTEXT`, `ERR_WEB_WAKE_LOCK_REQUEST_FAILED`, `ERR_WEB_WAKE_LOCK_ABORTED`, and `ERR_WEB_WAKE_LOCK_RELEASE_FAILED`; Service Workers use `ERR_WEB_SERVICE_WORKER_UNSUPPORTED`, `ERR_WEB_SERVICE_WORKER_SECURE_CONTEXT`, `ERR_WEB_SERVICE_WORKER_REGISTER_FAILED`, and `ERR_WEB_SERVICE_WORKER_UNREGISTER_FAILED`. The legacy `getBatteryStatus` helper also returns `Result<string, WebError>`; its successful JSON string uses the same battery error codes. Fullscreen uses `ERR_WEB_FULLSCREEN_UNSUPPORTED`, `ERR_WEB_FULLSCREEN_SECURE_CONTEXT`, `ERR_WEB_FULLSCREEN_ABORTED`, `ERR_WEB_FULLSCREEN_REQUEST_FAILED`, and `ERR_WEB_FULLSCREEN_EXIT_FAILED`. Sharing uses `ERR_WEB_SHARE_UNSUPPORTED`, `ERR_WEB_SHARE_SECURE_CONTEXT`, `ERR_WEB_SHARE_ABORTED`, `ERR_WEB_SHARE_PERMISSION_DENIED`, and `ERR_WEB_SHARE_FAILED`; app badges use `ERR_WEB_BADGE_UNSUPPORTED`, `ERR_WEB_BADGE_SECURE_CONTEXT`, `ERR_WEB_BADGE_SET_FAILED`, and `ERR_WEB_BADGE_CLEAR_FAILED`. Cache Storage uses `ERR_WEB_CACHE_UNSUPPORTED`, `ERR_WEB_CACHE_SECURE_CONTEXT`, `ERR_WEB_CACHE_PUT_FAILED`, `ERR_WEB_CACHE_MATCH_FAILED`, and `ERR_WEB_CACHE_DELETE_FAILED`. EyeDropper uses `ERR_WEB_EYEDROPPER_UNSUPPORTED`, `ERR_WEB_EYEDROPPER_SECURE_CONTEXT`, `ERR_WEB_EYEDROPPER_ABORTED`, and `ERR_WEB_EYEDROPPER_FAILED`; screenshot capture uses `ERR_WEB_SCREENSHOT_UNSUPPORTED`, `ERR_WEB_SCREENSHOT_INVALID_SELECTOR`, `ERR_WEB_SCREENSHOT_TARGET_NOT_FOUND`, `ERR_WEB_SCREENSHOT_CANVAS_UNAVAILABLE`, `ERR_WEB_SCREENSHOT_DIMENSIONS_INVALID`, and `ERR_WEB_SCREENSHOT_RENDER_FAILED`. IndexedDB helpers use `ERR_WEB_INDEXEDDB_UNSUPPORTED`, `ERR_WEB_INDEXEDDB_OPEN_FAILED`, and `ERR_WEB_INDEXEDDB_TRANSACTION_FAILED`; cache misses still resolve successfully with an empty string, and transaction/open failures never masquerade as empty data or a successful write.

Camera and microphone capture uses `ERR_WEB_MEDIA_UNSUPPORTED`, `ERR_WEB_MEDIA_SECURE_CONTEXT`, `ERR_WEB_MEDIA_PERMISSION_DENIED`, `ERR_WEB_MEDIA_ABORTED`, and `ERR_WEB_MEDIA_REQUEST_FAILED`; display capture uses the corresponding `ERR_WEB_DISPLAY_CAPTURE_*` codes. Both capture APIs require a secure context and user activation; display capture additionally requires a fresh user choice for each request.

`resizeImage`, `cropImage`, and `extractDominantColor` return `Promise<Result<string, WebError>>`; image decoding and canvas failures no longer return the original source as if the transformation succeeded. They use `ERR_WEB_IMAGE_CANVAS_UNSUPPORTED`, `ERR_WEB_IMAGE_DECODE_FAILED`, `ERR_WEB_IMAGE_DIMENSIONS_INVALID`, `ERR_WEB_IMAGE_CROP_OUT_OF_BOUNDS`, `ERR_WEB_IMAGE_CANVAS_CONTEXT_UNAVAILABLE`, `ERR_WEB_IMAGE_CANVAS_FAILED`, `ERR_WEB_IMAGE_TRANSFORM_FAILED`, `ERR_WEB_IMAGE_ENCODE_FAILED`, `ERR_WEB_IMAGE_INVALID_SOURCE`, and `ERR_WEB_IMAGE_READ_FAILED`. Transform dimensions are limited to 16,384 pixels per side and 64 megapixels to bound browser memory use. Crop coordinates must stay inside the decoded image.

```tyrus
import { cropImage, WebError } from "tyrus:web";

const cropAvatar = async (): Promise<void> => {
    const result = await cropImage("data:image/png;base64,...", 0, 0, 64, 64);
    match (result) {
        Ok(imageDataUrl) => { print(imageDataUrl); }
        Err(error) => { printError(error.code); }
    }
};
```

`createCanvasRecorder` returns `Ok("recording")` after start, `Ok(blobUrl)` after stop, and `Ok("")` when stop is called while inactive. Concurrent stop calls during finalization share the same result and blob URL; a new start is rejected until that finalization completes. Setup, duplicate start, invalid action, recording, encoding, unsupported MIME type, and owner disposal return `Err(WebError)` with stable codes: `ERR_WEB_CANVAS_RECORDER_UNSUPPORTED`, `ERR_WEB_CANVAS_RECORDER_INVALID_SELECTOR`, `ERR_WEB_CANVAS_RECORDER_ELEMENT_NOT_FOUND`, `ERR_WEB_CANVAS_RECORDER_MIME_UNSUPPORTED`, `ERR_WEB_CANVAS_RECORDER_ALREADY_ACTIVE`, `ERR_WEB_CANVAS_RECORDER_INVALID_ACTION`, `ERR_WEB_CANVAS_RECORDER_START_FAILED`, `ERR_WEB_CANVAS_RECORDER_STOP_FAILED`, `ERR_WEB_CANVAS_RECORDER_ENCODE_FAILED`, and `ERR_WEB_CANVAS_RECORDER_DISPOSED`. Disposing the creating owner stops the recorder and its tracks; revoke a returned blob URL with `revokeBlobUrl` after it is no longer needed.

```tyrus
import { createCanvasRecorder, revokeBlobUrl, WebError } from "tyrus:web";

const recordCanvas = createCanvasRecorder("#preview", "video/webm");
const finishRecording = async (): Promise<void> => {
    const result = await recordCanvas("stop");
    match (result) {
        Ok(blobUrl) => { print(blobUrl); revokeBlobUrl(blobUrl); }
        Err(error) => { printError(error.code); }
    }
};
```

## Browser API Requirements

Browser capabilities have different security and permission gates. Trigger APIs that require transient activation directly from a user event, and handle denial or missing support in the application.

| Browser capability | Requirements |
|--------------------|--------------|
| [Geolocation](https://developer.mozilla.org/en-US/docs/Web/API/Geolocation_API) | Secure context and user permission; no transient user activation is required by the API. |
| [Camera and microphone](https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getUserMedia) | Secure context and explicit user permission; browser and Permissions Policy may deny access. |
| [Screen capture](https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getDisplayMedia) | Secure context, transient user activation, and a fresh user choice for each capture request. |
| [Clipboard write](https://developer.mozilla.org/en-US/docs/Web/API/Clipboard/writeText) | Secure context; browsers may require transient activation or clipboard permission. |
| [Notifications](https://developer.mozilla.org/en-US/docs/Web/API/Notifications_API) | Secure context and user permission; request permission from a user gesture. |
| [Web Share](https://developer.mozilla.org/en-US/docs/Web/API/Web_Share_API) | Secure context, transient user activation, and permission under the `web-share` Permissions Policy; support varies by browser and device. |
| [Fullscreen](https://developer.mozilla.org/en-US/docs/Web/API/Element/requestFullscreen) | Secure context, transient user activation, and permission under the `fullscreen` Permissions Policy. |

`clipboardWriteText`, `clipboardReadText`, `copyToClipboard`, `readFromClipboard`, `copyElementText` and `clipboardWriteBlob` return `Ok(value)` on success and `Err(WebError)` on failure. Error codes distinguish an insecure context (`ERR_WEB_CLIPBOARD_SECURE_CONTEXT`), unsupported read or write (`ERR_WEB_CLIPBOARD_READ_UNSUPPORTED`, `ERR_WEB_CLIPBOARD_WRITE_UNSUPPORTED`, `ERR_WEB_CLIPBOARD_RICH_WRITE_UNSUPPORTED`), invalid or missing selector (`ERR_WEB_CLIPBOARD_INVALID_SELECTOR`, `ERR_WEB_CLIPBOARD_ELEMENT_NOT_FOUND`), denied permission (`ERR_WEB_CLIPBOARD_PERMISSION_DENIED`), cancellation (`ERR_WEB_CLIPBOARD_ABORTED`) and other read or write failures. Call clipboard operations directly from a user gesture such as a click because browsers may require transient activation. The APIs require a secure context, normally HTTPS or localhost.

`requestNotificationPermission` and `queryPermission` use the same `Promise<Result<string, WebError>>` contract. A resolved permission state such as `"denied"` is an `Ok` value; `Err` represents an unavailable API, insecure context, invalid permission name, rejected request, or failed query. Request notification permission from a user gesture. The codes are `ERR_WEB_NOTIFICATION_UNSUPPORTED`, `ERR_WEB_NOTIFICATION_SECURE_CONTEXT`, `ERR_WEB_NOTIFICATION_PERMISSION_DENIED`, `ERR_WEB_NOTIFICATION_REQUEST_FAILED`, `ERR_WEB_PERMISSION_QUERY_UNSUPPORTED`, `ERR_WEB_PERMISSION_SECURE_CONTEXT`, `ERR_WEB_PERMISSION_INVALID_NAME`, `ERR_WEB_PERMISSION_NAME_UNSUPPORTED`, and `ERR_WEB_PERMISSION_QUERY_FAILED`.

```tyrus
import { copyToClipboard, WebError } from "tyrus:web";

const copyText = async (): Promise<void> => {
    const result = await copyToClipboard("Copied from Tyrus");
    match (result) {
        Ok(_) => print("Clipboard updated");
        Err(error) => printError(error.code);
    }
};
```

The browser integration harness was run with Google Chrome 157.0.8103.78 and validates signal-driven DOM updates, route chunks, prefetch, retry, and the development inspector. It does not grant or exercise device permissions, clipboard access, notifications, sharing, or fullscreen; those capabilities and other browser versions are not covered by that result. Check the linked platform documentation and test the target browser and device before relying on them.
