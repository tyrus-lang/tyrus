---
title: tyrus:web
description: Reactive frontend web application primitives and DOM mounting.
---

# tyrus:web

`tyrus:web` provides the core primitives for building reactive web applications in Tyrus. It includes fine-grained reactivity through signals, Virtual DOM templates with native JSX/HTML syntax, and DOM mounting.

When targeting the web (`"target": "web"` in `tyrus.json`), the compiler lowers JSX and HTML elements directly into lightweight [`VNode`](./vnode.md) structures.

## Imports

<SignatureBlock label="Imports">import { Link, NavLink, Outlet, Route, Router, Routes, VNode, WebError, computed, effect, loadWasm, mount, navigate, rawHtml, signal, useLocation, useParams } from "tyrus:web";</SignatureBlock>

## Functions and Components

| Item | Signature | Purpose |
|------|-----------|---------|
| `mount` | `(selector: string, root: VNode) => void` | Mounts a virtual DOM component tree into a DOM element matching the selector. |
| `signal` | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Creates a fine-grained reactive state signal with a getter and setter. |
| `computed` | `<T>(fn: () => T) => Signal<T>` | Creates a derived reactive value that updates automatically when dependencies change. |
| `effect` | `(fn: () => void) => void` | Runs a side-effect function that tracks signals and re-runs when they change. |
| `rawHtml` | `(html: string) => VNode` | Produces a VNode from raw HTML without escaping. |
| `Router` | `(props: any, ...children: VNode[]) => VNode` | Top-level routing container that tracks browser navigation events. |
| `Routes` | `(props: any, ...children: VNode[]) => VNode` | Reactive route switcher that surgical-updates child views when path changes. |
| `Route` | `(props: RouteProps) => VNode` | Declares a URL path pattern and associated component. |
| `Link` | `(props: LinkProps, ...children: VNode[]) => VNode` | Renders an anchor tag that triggers client-side SPA navigation without page reload. |
| `NavLink` | `(props: NavLinkProps, ...children: VNode[]) => VNode` | Reactive navigation link that automatically applies the `active` class when selected. |
| `Outlet` | `() => VNode` | Placeholder rendering nested route content in persistent layouts. |
| `navigate` | `(to: string) => void` | Programmatically triggers client-side navigation. |
| `useParams` | `() => any` | Returns reactive signal with parameters extracted from route patterns (such as `:id`). |
| `useLocation` | `() => any` | Returns reactive signals for current pathname, search query, and hash. |
| `loadWasm` | `<T = any>(url: string) => Promise<T>` | Fetches and instantiates a WebAssembly binary module, returning typed clean exports. |

## Virtual DOM and Templates

Tyrus integrates HTML and JSX syntax directly into the compiler. Function components that return JSX or HTML elements have their return type automatically inferred as [`VNode`](./vnode.md). You do not need to import `VNode` or write an explicit `: VNode` return annotation on your components:

- **Automatic Type Inference**: The compiler infers `VNode` for any function returning JSX elements or fragments, keeping component signatures clean and uncluttered.
- **Tags**: Lowercase names (`<div>`, `<main>`, `<button>`) create standard HTML elements. PascalCase names (`<Counter />`, `<App />`) call component functions.
- **Attributes**: String literals (`class="card"`) and dynamic expressions (`id={props.id}`) bind attributes and event handlers.
- **Fragments**: `<>...</>` groups siblings without adding an extra wrapper DOM element.
- **Interpolation**: `{expr}` embeds values safely with automatic text escaping.

## Co-located Scoped CSS

Tyrus Web automatically scopes component stylesheets without configuration:

- **Sibling Convention**: Placing a `.css` file next to a `.tyr` component with the same name (for example `src/components/Header.css` next to `src/components/Header.tyr`) automatically pairs them.
- **Zero Imports**: You do not need to `@import` component stylesheets in `style.css` or write `import "./Header.css"` in your component.
- **Collision Prevention**: The compiler tags native HTML elements with `data-tyr="<Component>"` and transforms CSS selectors (for example `.nav-item` becomes `[data-tyr="Header"] .nav-item, [data-tyr="Header"].nav-item`), ensuring rules never leak across components.
- **Bundled Output**: During `tyrus build`, component styles are compiled into `target/web/app.css` and injected dynamically into the document `<head>` on startup.

## Reactive Props and Dynamic Attributes

- **Component Props as Reactive Getters**: When passing dynamic expressions or signals to child components (`<Header currentRoute={route} />`), the compiler emits them as reactive getters (`get currentRoute() { return route(); }`).
- **Fine-Grained DOM Bindings**: Dynamic expressions in native element attributes (such as `class={props.currentRoute === "signal" ? "active" : ""}`) are wrapped in reactive accessor functions, allowing targeted DOM updates without re-rendering the surrounding tree.

## Declarative SPA Router

`tyrus:web` includes a signal-based client-side router inspired by modern reactive architectures:

- **Signal-Driven Routing**: Router state is tracked by a reactive `currentPath` signal. Layout components like `<Header>` remain mounted across page transitions; only active route content is replaced surgically.
- **`<Router>` and `<Routes>`**: Wrap your navigation tree in `<Router>`, and declare your route branches inside `<Routes>`.
- **`<Route path="..." component={...} />`**: Maps exact paths (`/signal`), wildcards (`*`), or parameterized routes (`/user/:id`).
- **`<NavLink to="...">` vs `<Link to="...">`**: `<Link>` intercepts navigation without full page reloads. `<NavLink>` additionally listens to the route signal and automatically toggles the `active` CSS class when matching the current path.
- **`navigate(path)` and `useParams()`**: Imperative navigation helper and typed route parameter extraction.

## WebAssembly Modules (`src/wasm/`)

Tyrus automates WebAssembly module development in web projects:

- **Automated Directory Discovery**: Any `.tyr` file placed under `src/wasm/` (such as `src/wasm/math.tyr`) is automatically detected by `tyrus build`.
- **Clean Output Separation**: Native `.wasm` binaries are compiled directly into `public/wasm/<module>.wasm`, keeping source files in `src/wasm/` clean and free of compiled binary artifacts.
- **Native WASM Compilation**: Compiles the source using the Tyrus WebAssembly LLVM backend directly to `.wasm` binaries without requiring external C toolchains or manual link scripts.
- **`loadWasm(url)` Helper**: Built-in runtime utility that fetches, instantiates, sets up safety panic hooks, and returns clean typed exports. You can call it with a simple module name (`loadWasm("math")`) or an explicit path (`loadWasm("./public/wasm/math.wasm")`).

## Production Distribution (`dist/`)

Running `tyrus build` generates a self-contained production distribution in `dist/`:

- **Clean HTML Entry**: `dist/index.html` references clean relative bundles (`./app.css` and `./app.js`) without any reference to `target/`.
- **Unified CSS**: Combines global stylesheets (`style.css`) and component-scoped styles (`[data-tyr="..."]`) into `dist/app.css`.
- **Structured Static Assets**: Copies the entire `public/` directory into `dist/public/`, keeping assets organized (`dist/public/wasm/<module>.wasm`, `dist/public/favicon.png`, `dist/public/tyrus-logo.png`) without cluttering the distribution root.

## Types

| Type | Description |
|------|-------------|
| [`VNode`](./vnode.md) | Opaque virtual DOM node generated by JSX elements and web helpers. |
| [`WebError`](./types.md#weberror) | Structured error returned or thrown on web runtime operations. |
| `RouteProps` | Route declaration properties: `{ path: string, component?: unknown }`. |
| `LinkProps` | Client-side link properties: `{ to: string, class?: string }`. |
| `NavLinkProps` | Reactive navigation link properties: `{ to: string, class?: string, activeClass?: string }`. |

## Example

<!-- @include: ../../.fragments/modules/web/index/example.md -->
