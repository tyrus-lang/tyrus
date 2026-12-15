---
title: tyrus:web
description: Reactive frontend web application primitives, DOM mounting, and routing.
---

# tyrus:web

`tyrus:web` provides the core primitives for building reactive Single Page Applications (SPA) in Tyrus. It includes fine-grained reactivity through signals, automatic Virtual DOM lowering for native JSX templates, co-located scoped CSS, a declarative SPA router, and native WebAssembly integration.

## Imports

<SignatureBlock label="Imports">import { ErrorBoundary, ErrorBoundaryProps, DragEvent, EventTarget, FocusEvent, For, ForProps, VirtualFor, VirtualForProps, FormEvent, KeyboardEvent, Link, LinkProps, Match, MatchProps, MouseEvent, NavLink, NavLinkProps, Outlet, Portal, PortalProps, Route, RouteProps, Router, Routes, Show, ShowProps, Switch, SwitchProps, SafeHtml, WebError, batch, clearInterval, clearStorage, clearTimeout, copyElementText, clipboardWriteBlob, copyToClipboard, escapeHtmlToSafeHtml, computed, createTask, effect, fetchJson, fetchText, getStorageItem, loadWasm, location, mount, navigate, onCleanup, onMount, onOnlineChange, params, patchJson, queryPermission, postJson, putJson, deleteJson, unsafeRawHtml, removeStorageItem, readFromClipboard, requestNotificationPermission, renderToString, resource, setInterval, setStorageItem, setTimeout, setTitle, setSignalValue, Signal, signal, startTransition, TouchEvent, Suspense, SuspenseProps, Task, TaskHandle, transition, untrack, windowScroll, windowSize } from "tyrus:web";</SignatureBlock>

## Exported Items

| Item | Signature | Purpose |
|------|-----------|---------|
| [`signal`](./signal.md) | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Creates a fine-grained reactive state container. |
| [`setSignalValue`](./signal.md#storing-function-values) | `<T>(setter: (value: T) => void, value: T) => void` | Stores a value directly when it is a function, bypassing updater interpretation. |
| [`computed`](./computed.md) | `<T>(fn: () => T) => Signal<T>` | Creates a derived reactive value with automatic dependency tracking. |
| [`effect`](./effect.md) | `(fn: () => void \| (() => void)) => void` | Runs a side-effect function that tracks signals and re-runs on changes. |
| [`batch`](./signal.md) | `<T>(fn: () => T) => T` | Suppresses intermediate notifications and commits state changes at once. |
| [`untrack`](./signal.md#untrack) | `<T>(fn: () => T) => T` | Evaluates a function without registering dependencies in the calling reactive scope. |
| [`createRoot`](./signal.md#createroot) | `<T>(fn: (dispose: () => void, registerCleanup: (cleanup: () => void) => void) => T) => T` | Runs an isolated computation root with disposal and owner-bound cleanup registration. |
| [`Show`](./types/showprops.md) | `(props: ShowProps) => VNode` | Declarative conditional rendering without unmounting the entire tree. |
| [`For`](./for.md) | `(props: ForProps) => VNode` | List rendering with optional `keyBy` reconciliation, item scopes, and fallback. |
| [`VirtualFor`](./virtual-for.md) | `(props: VirtualForProps) => VNode` | Renders a fixed-height keyed collection window with overscan and accessible scroll container. |
| [`Switch`](./types/switchprops.md) | `(props?: SwitchProps) => VNode` | Multi-branch conditional container rendering the first matching branch. |
| [`Match`](./types/matchprops.md) | `(props: MatchProps) => VNode` | Conditional branch evaluated sequentially inside `<Switch>`. |
| [`ErrorBoundary`](./error-boundary.md) | `(props: ErrorBoundaryProps) => VNode` | Catches child rendering, effect, event handler, and resource fetcher failures and displays fallback UI. |
| [`Suspense`](./suspense.md) | `(props: SuspenseProps) => VNode` | Coordinates resources and Promises returned from descendant event handlers, effects, and `onMount` callbacks. |
| [`Task`](./tasks.md) | (props: { task: TaskHandle<T, E>; autoRun?: boolean }) => VNode | Runs an owner-scoped task and cancels it when the component owner is disposed. |
| [Accessibility diagnostics](./accessibility.md) | Compiler and Language Server warnings | Checks common accessible names, local ID references, and keyboard alternatives for JSX interactions. |
| [`resource`](./suspense.md) | `<T>(fetcher: (signal: unknown) => Promise<T>, initial?: T) => [Resource<T>, () => void]` | Creates an asynchronous reactive data resource with pending, success, error, and cancelled states, preserves the last value during refetch, and supports explicit cancellation. |
| [`createTask`](./tasks.md) | <T, E>(work: (signal: unknown) => Promise<Result<T, E>>, concurrency?: string) => TaskHandle<T, E> | Creates a repeatable task with typed Result states and latest, parallel, or queue concurrency. |
| [`transition`](./transitions.md) | `() => [() => boolean, (fn: () => unknown) => Promise<void>]` | Tracks overlapping work with a scoped pending signal. |
| [`startTransition`](./transitions.md) | `(fn: () => unknown) => Promise<void>` | Yields one browser timer task before callback execution and tracks overlapping work globally. |
| [`renderToString`](./ssr.md) | `(vnode: VNode) => string` | Synchronously serializes a virtual DOM tree to static HTML; it does not provide server request handling or hydration. |
| [`Portal`](./portal.md) | `(props?: PortalProps, ...children: VNode[]) => VNode` | Mounts child virtual DOM nodes into a target DOM container or document.body. |
| [`Dynamic`](./dynamic.md) | `(props: DynamicProps, ...children: VNode[]) => VNode` | Renders a component or tag determined dynamically at runtime. |
| [`onMount`](./lifecycle.md) | `<T>(fn: () => T) => void` | Schedules a lifecycle callback to execute once after DOM mounting. |
| [`onOnlineChange`](./lifecycle.md) | `(callback: (online: boolean) => void) => () => void` | Subscribes to browser connectivity changes with shared listeners and owner-scoped callback context. |
| [Forms](./forms.md) | `createForm` and `createFieldValidator` | Reactive field values, validation state, repeated browser form fields, and submission tracking. |
| [`onCleanup`](./lifecycle.md) | `(fn: () => void) => void` | Registers a disposal handler for reactive scope cleanup. |
| [`mount`](./mount.md) | `(selector: string, root: VNode) => () => void` | Mounts a virtual DOM tree and returns an idempotent function to dispose it. |
| [`unsafeRawHtml`](./raw-html.md) | `(html: SafeHtml) => VNode` | Produces an unescaped HTML virtual DOM node from an opaque safe value. |
| [`sanitizeHtml`](./raw-html.md) | `(html: string) => SafeHtml` | Sanitizes HTML markup and returns the opaque `SafeHtml` type. |
| [`escapeHtmlToSafeHtml`](./raw-html.md) | `(text: string) => SafeHtml` | Escapes text and returns it as opaque `SafeHtml` for the raw HTML boundary. |
| [`Router`](./router.md) | `(props: any, ...children: VNode[]) => VNode` | Top-level routing container that tracks browser navigation. |
| [`Routes`](./router.md) | `(props: any, ...children: VNode[]) => VNode` | Reactive route switcher that surgical-updates matching views. |
| [`Route`](./route.md) | `(props: RouteProps) => VNode` | Declares a URL path pattern and associated view component. |
| [`Link`](./link.md) | `(props: LinkProps, ...children: VNode[]) => VNode` | Client-side navigation link without full page reloads. |
| [`NavLink`](./link.md) | `(props: NavLinkProps, ...children: VNode[]) => VNode` | Reactive navigation link that automatically toggles the active CSS class. |
| [`Outlet`](./outlet.md) | `() => VNode` | Placeholder rendering matched nested route content in persistent layouts. |
| [`navigate`](./navigate.md) | `(to: string) => void` | Programmatically triggers client-side router navigation. |
| [`params`](./router-primitives.md) | `() => Record<string, string>` | Returns a reactive view of the parameters extracted from the active route. |
| [`location`](./router-primitives.md) | `() => LocationInfo` | Returns accessors for current pathname, search query, and hash. |
| [`fetchJson`](./index.md) | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Performs an HTTP GET fetch in the browser and returns parsed JSON or a structured error. |
| [`postJson`](./index.md) | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Performs an HTTP POST fetch with a JSON body and returns parsed JSON or a structured error. |
| `putJson` / `patchJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Performs an HTTP PUT or PATCH fetch and returns parsed JSON or a structured error. |
| `deleteJson` | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Performs an HTTP DELETE fetch and returns parsed JSON or a structured error. |
| `fetchText` | `(url: string, signal?: unknown) => Promise<Result<string, WebError>>` | Performs an HTTP fetch and returns text or a structured error. |
| [`setTitle`](./lifecycle.md) | `(title: string) => void` | Sets the browser document title reactively or imperatively. |
| [`getStorageItem`](./lifecycle.md) | `(key: string) => string?` | Reads an item from browser localStorage. |
| [`setStorageItem`](./lifecycle.md) | `(key: string, value: string) => void` | Writes a key-value pair to browser localStorage. |
| [`removeStorageItem`](./lifecycle.md) | `(key: string) => void` | Deletes an entry from browser localStorage. |
| [`clearStorage`](./lifecycle.md) | `() => void` | Clears all entries from browser localStorage. |
| [`getSessionItem`](./lifecycle.md) | `(key: string) => string?` | Reads an entry from browser sessionStorage. |
| [`setSessionItem`](./lifecycle.md) | `(key: string, value: string) => void` | Writes an entry to browser sessionStorage. |
| [`removeSessionItem`](./lifecycle.md) | `(key: string) => void` | Removes an entry from browser sessionStorage. |
| [`clearSession`](./lifecycle.md) | `() => void` | Clears all entries from browser sessionStorage. |
| [`getCookie`](./lifecycle.md) | `(name: string) => string?` | Reads a cookie value by name from document.cookie. |
| [`setCookie`](./lifecycle.md) | `(name: string, value: string) => void` | Writes a cookie to document.cookie. |
| [`removeCookie`](./lifecycle.md) | `(name: string) => void` | Removes a cookie from document.cookie. |
| [`clipboardWriteText`](./lifecycle.md) | `(text: string) => Promise<Result<void, WebError>>` | Writes text to the system clipboard and returns structured browser errors. |
| [`clipboardReadText`](./lifecycle.md) | `() => Promise<Result<string, WebError>>` | Reads text from the system clipboard and returns structured browser errors. |
| [`copyToClipboard`](./lifecycle.md) | `(text: string) => Promise<Result<boolean, WebError>>` | Writes clipboard text with structured errors for unsupported browsers, insecure contexts, denied permission, cancellation, or operation failure. |
| [`readFromClipboard`](./lifecycle.md) | `() => Promise<Result<string, WebError>>` | Reads clipboard text with structured errors for unsupported browsers, insecure contexts, denied permission, cancellation, or operation failure. |
| [`copyElementText`](./lifecycle.md) | `(selector: string) => Promise<Result<boolean, WebError>>` | Copies an element's text content and returns structured selector, security, permission, and browser errors. |
| [`clipboardWriteBlob`](./lifecycle.md) | `(blobData: string, mimeType: string) => Promise<Result<boolean, WebError>>` | Writes rich clipboard data and returns structured support, security, permission, and browser errors. |
| [`requestAnimationFrame`](./lifecycle.md) | `(fn: () => void) => i32` | Schedules a callback before next repaint. |
| [`cancelAnimationFrame`](./lifecycle.md) | `(id: i32) => void` | Cancels an animation frame request. |
| [`performanceNow`](./lifecycle.md) | `() => f64` | Returns a high-resolution timestamp in milliseconds. |
| [`scrollTo`](./lifecycle.md) | `(x: i32, y: i32) => void` | Scrolls window to specific coordinates. |
| [`scrollBy`](./lifecycle.md) | `(x: i32, y: i32) => void` | Scrolls document by given offset. |
| [`isOnline`](./lifecycle.md) | `() => boolean` | Returns true if browser is online. |
| [`vibrate`](./lifecycle.md) | `(durationMs: i32) => boolean` | Pulses vibration hardware if supported. |
| [`prefersColorScheme`](./lifecycle.md) | `() => string` | Returns system color scheme preference. |
| [`prefersReducedMotion`](./lifecycle.md) | `() => boolean` | Checks if reduced motion is requested. |
| [`setCssVariable`](./lifecycle.md) | `(name: string, value: string) => void` | Sets a root CSS variable. |
| [`getCssVariable`](./lifecycle.md) | `(name: string) => string` | Reads a computed CSS variable. |
| [`requestFullscreen`](./lifecycle.md) | `() => Promise<Result<void, WebError>>` | Requests fullscreen mode and reports unsupported API, insecure context, cancellation, or browser failures. |
| [`exitFullscreen`](./lifecycle.md) | `() => Promise<Result<void, WebError>>` | Exits fullscreen mode and reports unsupported API or browser failures. |
| [`isFullscreen`](./lifecycle.md) | `() => boolean` | Returns true if in fullscreen mode. |
| [`requestIdleCallback`](./lifecycle.md) | `(fn: () => void) => i32` | Schedules callback during idle periods. |
| [`cancelIdleCallback`](./lifecycle.md) | `(id: i32) => void` | Cancels scheduled idle callback. |
| [`speak`](./lifecycle.md) | `(text: string) => void` | Synthesizes vocal speech from text. |
| [`cancelSpeech`](./lifecycle.md) | `() => void` | Cancels active speech synthesis. |
| [`share`](./lifecycle.md) | `(title: string, text: string, url: string) => Promise<Result<void, WebError>>` | Invokes native sharing and returns structured unsupported, insecure-context, cancellation, permission, or browser errors. |
| [`canShare`](./lifecycle.md) | `() => boolean` | Checks if native sharing is supported. |
| [`requestNotificationPermission`](./lifecycle.md) | `() => Promise<Result<string, WebError>>` | Requests permission for system notifications and reports browser failures with stable codes. |
| [`queryPermission`](./lifecycle.md) | `(name: string) => Promise<Result<string, WebError>>` | Queries browser permission state and reports unsupported APIs or query failures with stable codes. |
| [`showNotification`](./lifecycle.md) | `(title: string, body: string) => void` | Displays a system notification. |
| [`setAppBadge`](./lifecycle.md) | `(count: i32) => Promise<Result<void, WebError>>` | Sets the app icon badge or returns structured support, security, and browser errors. |
| [`clearAppBadge`](./lifecycle.md) | `() => Promise<Result<void, WebError>>` | Clears the app icon badge or returns structured support, security, and browser errors. |
| [`windowWidth`](./lifecycle.md) | `() => i32` | Returns window inner width in pixels. |
| [`windowHeight`](./lifecycle.md) | `() => i32` | Returns window inner height in pixels. |
| [`windowSize`](./lifecycle.md#reactive-window-dimensions) | `() => [() => i32, () => i32]` | Returns reactive window width and height, sharing one resize listener across active owners. |
| [`windowScrollX`](./lifecycle.md) | `() => i32` | Returns window horizontal scroll coordinate. |
| [`windowScrollY`](./lifecycle.md) | `() => i32` | Returns window vertical scroll coordinate. |
| [`windowScroll`](./lifecycle.md#reactive-window-dimensions) | `() => [() => i32, () => i32]` | Returns reactive horizontal and vertical scroll coordinates, sharing one listener across active owners. |
| [`getCurrentPosition`](./lifecycle.md) | `() => Promise<Result<GeoPosition, WebError>>` | Retrieves the current geographic position or returns a structured browser error. |
| [`getBattery`](./lifecycle.md) | `() => Promise<Result<BatteryInfo, WebError>>` | Returns device battery status or a structured unsupported/read error. |
| [`requestWakeLock`](./lifecycle.md) | `() => Promise<Result<boolean, WebError>>` | Requests a screen wake lock and reports unsupported, insecure-context, denied, or aborted requests. |
| [`releaseWakeLock`](./lifecycle.md) | `() => Promise<Result<void, WebError>>` | Releases an active screen wake lock and reports release failures. |
| [`broadcastPost`](./lifecycle.md) | `(channel: string, message: string) => void` | Broadcasts message across browser tabs. |
| [`broadcastSubscribe`](./lifecycle.md) | `(channel: string, handler: (message: string) => void) => () => void` | Subscribes to cross-tab broadcast messages. |
| [`registerServiceWorker`](./lifecycle.md) | `(scriptUrl: string) => Promise<Result<void, WebError>>` | Registers a Service Worker script or returns a structured browser error; offline request handling depends on the worker implementation. |
| [`unregisterServiceWorker`](./lifecycle.md) | `() => Promise<Result<boolean, WebError>>` | Unregisters the active Service Worker registration and reports lookup or unregister failures. |
| [`announce`](./lifecycle.md) | `(message: string) => void` | Injects message into ARIA live region. |
| [`createIntersectionObserver`](./lifecycle.md) | `(selector: string, callback: (isIntersecting: boolean) => void) => () => void` | Observes viewport element intersection. |
| [`createResizeObserver`](./lifecycle.md) | `(selector: string, callback: (width: i32, height: i32) => void) => () => void` | Observes element size changes. |
| [`loadWasm`](./wasm.md) | `<T>(url: string, imports?: unknown) => Promise<Result<T, WebError>>` | Fetches and instantiates a WebAssembly module, returning recoverable failures as `WebError`. |

## Core Concepts

- [Scoped CSS](./scoped-css.md): zero-configuration component styling using companion `.css` files.
- [WebAssembly](./wasm.md): build and consume high-performance native `.wasm` modules directly from `src/wasm/`.
- [Virtual DOM (`VNode`)](./vnode.md): opaque element representation with automatic compiler type inference.
- [Types and Errors](./types.md): structured representations for route properties, links, and errors.

## Tailwind CSS

Set `project.target` to `web` and `css.tailwind` to `true` in `tyrus.json`. Tyrus continues to accept the former top-level `tailwind` key in existing projects, but new configurations should use `css.tailwind`. `tyrus new --target web` asks whether to enable this option and prepares the official standalone Tailwind CSS 4.3.5 CLI; manually enabling it prepares the CLI before the next `tyrus build` or `tyrus dev`. The executable is cached per user and its SHA-256 is checked against the release checksum before installation. If setup fails, Tyrus reports the error and retries after five seconds until it succeeds or you stop the process with Ctrl+C. Web builds invoke Tailwind to scan `.tyr` sources and `index.html`, then combine its output with the app stylesheet. Component CSS remains scoped by Tyrus with its `data-tyr` selectors. During `tyrus dev`, changes to `app.js`, including Tailwind class changes in `.tyr` files, reload the page automatically; changes only to `app.css` update its stylesheet link without a page reload. If no matching link exists, Tyrus reloads the page. The page checks for changes once per second and pauses while its tab is hidden, checking again as soon as the tab becomes visible.

```json
{
  "project": { "target": "web" },
  "css": { "tailwind": true }
}
```

## Browser Environment Variables

Browser bundles are public files. A web build inlines only variables declared in the configured `security.envFile` whose names begin with `TYRUS_PUBLIC_`; never put credentials, signing keys, or private tokens behind this prefix. The build environment overrides the value from the env file unless `security.envSealed` is enabled, matching native lookup precedence. Values are parsed using their declared `@type` and checked against their validators before being emitted as JavaScript literals. Access them with `process.env.TYRUS_PUBLIC_API_URL`. Access to a private variable or to the whole `process.env` object fails the web build, so private values cannot silently become browser code. Treat every `TYRUS_PUBLIC_*` value as visible to anyone who downloads the bundle.

```env
# @type(string)
TYRUS_PUBLIC_API_URL=https://api.example.com
```

```tyrus
const apiUrl: string = process.env.TYRUS_PUBLIC_API_URL;
```

## Handling JSON Results

All HTTP helpers (`fetchJson`, `postJson`, `putJson`, `patchJson`, `deleteJson`, and `fetchText`) resolve with `Ok(value)` on success or `Err(WebError)` on request, HTTP status, cancellation, serialization, or body-reading failure. Handle the error with `onfail`; the generic type describes the expected JSON shape and is not runtime schema validation.

```tyrus
import { WebError, fetchJson, signal } from "tyrus:web";

interface Post {
    id: usize;
    title: string;
}

async function loadPosts(): Promise<void> {
    let [failureCode, setFailureCode] = signal<string>("");
    const posts: Post[] = await fetchJson<Post[]>("/api/posts") onfail {
        setFailureCode(posts.code);
        return;
    };
}
```

`WebError.code` is stable and suitable for programmatic handling. Prefixes are `FETCH`, `POST`, `PUT`, `PATCH`, `DELETE`, and `TEXT`; each method uses request, HTTP, and body-reading codes as appropriate, and methods with a body can also return `*_SERIALIZE`.

## Reactive Ownership

A functional component owns its rendered subtree and disposes it when the branch or route is removed. An effect owns its subscriptions and per-run cleanup; a computed value is disposed with its creating owner. A resource aborts its active request when that owner is disposed. DOM listeners and browser helpers that document owner support register their disposer with the active owner; call the returned disposer directly when work must end earlier. Owners and disposers are idempotent.

## Development Inspector

When a web project runs through `tyrus dev`, the browser receives a development-only reactive inspector. Open it with `Alt+Shift+Y` to inspect signals, computed values, active effects, resources, owners, dependency IDs, and the recent event timeline. Filters cover component, route, node kind, and text search. Signal and effect records resolve to Tyrus source file, line, and column through development source maps for the app entry and lazy route chunks; locations point to the nearest emitted statement mapping. String contents and object values are redacted, the in-memory timeline is limited to 500 events, and no debug data is sent outside the browser. Select **Open separate window** to move the inspector into a full-window development panel while keeping the application viewport unobstructed; the panel reads the snapshot from the same-origin application window.

## Build Metadata

`tyrus build` writes `target/web/module-graph.json` and `dist/module-graph.json`. The manifest records Tyrus modules, resolved static imports, type-only imports, each module's range in the flattened program, exported compiler symbols, and route chunks with their scoped stylesheets. Imported module exports used as route `component` values are emitted as separate JavaScript chunks and loaded on first render; shared modules and the runtime remain in `app.js`. A loading status and retry control handle download state. `Link` and `NavLink` accept `prefetch={true}` to load a matching route on pointer hover or keyboard focus; this is disabled by default and shares in-flight requests with navigation. Inline components and `element` routes remain in the initial bundle.

## Deployment

The version 3 manifest stays at `dist/module-graph.json`; `dynamicImports` maps the `app.js` entry to route modules, and `lazyChunks` records each chunk, export, and optional stylesheet. JavaScript and CSS chunk names include content fingerprints, so a static host can cache those files as immutable; keep `app.js`, `app.css`, and the manifest revalidated so a new build can point to the current chunk names. The generated entry and chunk references are relative, so the output can live under a URL subdirectory when the host preserves the `app.js` and `chunks/` layout. Tyrus does not generate a service worker or offline cache, and it does not currently provide a base-path setting.

## Production Builds

`tyrus build --release` compiles the native program with release optimizations and writes compact JavaScript for `dist/app.js` and every route chunk; when the application emits CSS, `dist/app.css` is compacted as well. The build removes JavaScript comments and unnecessary whitespace while preserving line boundaries, strings, regular expressions, and template literal contents. It does not rename identifiers or perform tree shaking.
