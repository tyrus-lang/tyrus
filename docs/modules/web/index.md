---
title: tyrus:web
description: Reactive frontend web application primitives, DOM mounting, and routing.
---

# tyrus:web

`tyrus:web` provides the core primitives for building reactive Single Page Applications (SPA) in Tyrus. It includes fine-grained reactivity through signals, automatic Virtual DOM lowering for native JSX templates, co-located scoped CSS, a declarative SPA router, and native WebAssembly integration.

## Imports

Import each name from `tyrus:web` by name, including the types a type annotation mentions:

<!-- @include: ../../.fragments/modules/web/index/imports.md -->

## Reference by Topic

Every export of `tyrus:web`, grouped by the page that documents it. To choose between branches in a component, see [Conditional Rendering](./conditional-rendering.md).

### Components

<!-- @include: ../../.fragments/modules/web/index/components.md -->

### Reactivity

<!-- @include: ../../.fragments/modules/web/index/reactivity.md -->

### Lifecycle

<!-- @include: ../../.fragments/modules/web/index/lifecycle.md -->

### Mounting and Rendering

<!-- @include: ../../.fragments/modules/web/index/rendering.md -->

### Routing

<!-- @include: ../../.fragments/modules/web/index/routing.md -->

### Forms

<!-- @include: ../../.fragments/modules/web/index/forms.md -->

### Timers and Scheduling

<!-- @include: ../../.fragments/modules/web/index/timers.md -->

### HTTP and Networking

<!-- @include: ../../.fragments/modules/web/index/networking.md -->

### Storage

<!-- @include: ../../.fragments/modules/web/index/storage.md -->

### Clipboard

<!-- @include: ../../.fragments/modules/web/index/clipboard.md -->

### DOM and Elements

<!-- @include: ../../.fragments/modules/web/index/dom.md -->

### Page, History and Scrolling

<!-- @include: ../../.fragments/modules/web/index/page.md -->

### Files and Downloads

<!-- @include: ../../.fragments/modules/web/index/files.md -->

### Device and Browser Capabilities

<!-- @include: ../../.fragments/modules/web/index/device.md -->

### Media, Audio and Speech

<!-- @include: ../../.fragments/modules/web/index/media.md -->

### Interaction, Gestures and Animation

<!-- @include: ../../.fragments/modules/web/index/interaction.md -->

### Text, Formatting and Encoding

<!-- @include: ../../.fragments/modules/web/index/text-utilities.md -->

### Workers and Messaging

<!-- @include: ../../.fragments/modules/web/index/workers.md -->

### Reactive Utilities

<!-- @include: ../../.fragments/modules/web/index/reactive-utilities.md -->

### Types

<!-- @include: ../../.fragments/modules/web/index/types.md -->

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

## Language Behavior in the Browser

A web project is written to JavaScript, with no native program. The language behaves as it does elsewhere: `match`, `defer`, `?`, `onfail`, integer division, value copies, comparisons, and `await` in any position give the same results, and an out-of-bounds index or an integer division by zero stops the program with an error. The differences are:

- Integers are exact up to 9007199254740991 (2^53 - 1) in absolute value. Larger `i64`, `u64`, and `i128` values lose precision; keep large identifiers as `string`.
- Integer overflow does not stop the program: the result keeps growing past the limits of the type.
- `tyrus check` refuses what a page does not have. [`E3318`](../../language/errors.md) reports an import of a module that runs natively, such as `tyrus:fs`, and [`E3319`](../../language/errors.md) reports a value or method without a browser equivalent, such as `decimal`.
- A page has one kind of number and no `char`. `typeof`, `is`, and `print` on a union whose variants are the same JavaScript value, such as `i32 | f64`, are `E3319`.
- Validator decorators are not checked on the page; validate forms with [`createFieldValidator`](./forms.md) and keep the validators where the data is received.

## Reactive Ownership

A functional component owns its rendered subtree and disposes it when the branch or route is removed. An effect owns its subscriptions and per-run cleanup; a computed value is disposed with its creating owner. A resource aborts its active request when that owner is disposed. DOM listeners and browser helpers that document owner support register their disposer with the active owner; call the returned disposer directly when work must end earlier. Owners and disposers are idempotent.

## Development Inspector

When a web project runs through `tyrus dev`, the browser receives a development-only reactive inspector. Open it with `Alt+Shift+Y` to inspect signals, computed values, active effects, resources, owners, dependency IDs, and the recent event timeline. Filters cover component, route, node kind, and text search. Signal and effect records resolve to Tyrus source file, line, and column through development source maps for the app entry and lazy route chunks; locations point to the nearest emitted statement mapping. String contents and object values are redacted, the in-memory timeline is limited to 500 events, and no debug data is sent outside the browser. Select **Open separate window** to move the inspector into a full-window development panel while keeping the application viewport unobstructed; the panel reads the snapshot from the same-origin application window.

## Build Metadata

`tyrus build` writes `target/web/module-graph.json` and `dist/module-graph.json`. The manifest records Tyrus modules, resolved static imports, type-only imports, each module's range in the flattened program, exported compiler symbols, and route chunks with their scoped stylesheets. Imported module exports used as route `component` values are emitted as separate JavaScript chunks and loaded on first render; shared modules and the runtime remain in `app.js`. A loading status and retry control handle download state. `Link` and `NavLink` accept `prefetch={true}` to load a matching route on pointer hover or keyboard focus; this is disabled by default and shares in-flight requests with navigation. Inline components and `element` routes remain in the initial bundle.

## Deployment

The version 3 manifest stays at `dist/module-graph.json`; `dynamicImports` maps the `app.js` entry to route modules, and `lazyChunks` records each chunk, export, and optional stylesheet. JavaScript and CSS chunk names include content fingerprints, so a static host can cache those files as immutable; keep `app.js`, `app.css`, and the manifest revalidated so a new build can point to the current chunk names. The generated entry and chunk references are relative, so the output can live under a URL subdirectory when the host preserves the `app.js` and `chunks/` layout. Tyrus does not generate a service worker or offline cache, and it does not currently provide a base-path setting.

## Production Builds

`tyrus build --release` writes compact JavaScript for `dist/app.js` and every route chunk; when the application emits CSS, `dist/app.css` is compacted as well. The build removes JavaScript comments and unnecessary whitespace while preserving line boundaries, strings, regular expressions, and template literal contents. It does not rename identifiers or perform tree shaking.
