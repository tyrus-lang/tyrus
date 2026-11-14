---
title: tyrus:web
description: Reactive frontend web application primitives, DOM mounting, and routing.
---

# tyrus:web

`tyrus:web` provides the core primitives for building reactive Single Page Applications (SPA) in Tyrus. It includes fine-grained reactivity through signals, automatic Virtual DOM lowering for native JSX templates, co-located scoped CSS, a declarative SPA router, and native WebAssembly integration.

## Imports

<SignatureBlock label="Imports">import { EventTarget, FormEvent, Link, NavLink, Outlet, Route, Router, Routes, VNode, WebError, computed, effect, loadWasm, mount, navigate, onCleanup, onMount, rawHtml, signal, useLocation, useParams } from "tyrus:web";</SignatureBlock>

## Exported Items

| Item | Signature | Purpose |
|------|-----------|---------|
| [`signal`](./signal.md) | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Creates a fine-grained reactive state container. |
| [`computed`](./computed.md) | `<T>(fn: () => T) => Signal<T>` | Creates a derived reactive value with automatic dependency tracking. |
| [`effect`](./effect.md) | `(fn: () => void \| (() => void)) => void` | Runs a side-effect function that tracks signals and re-runs on changes. |
| [`onMount`](./lifecycle.md) | `<T>(fn: () => T) => void` | Schedules a lifecycle callback to execute once after DOM mounting. |
| [`onCleanup`](./lifecycle.md) | `(fn: () => void) => void` | Registers a disposal handler for reactive scope cleanup. |
| [`mount`](./mount.md) | `(selector: string, root: VNode) => void` | Mounts a virtual DOM component tree into a browser DOM element. |
| [`rawHtml`](./raw-html.md) | `(html: string) => VNode` | Produces an unescaped HTML virtual DOM node. |
| [`Router`](./router.md) | `(props: any, ...children: VNode[]) => VNode` | Top-level routing container that tracks browser navigation. |
| [`Routes`](./router.md) | `(props: any, ...children: VNode[]) => VNode` | Reactive route switcher that surgical-updates matching views. |
| [`Route`](./route.md) | `(props: RouteProps) => VNode` | Declares a URL path pattern and associated view component. |
| [`Link`](./link.md) | `(props: LinkProps, ...children: VNode[]) => VNode` | Client-side navigation link without full page reloads. |
| [`NavLink`](./link.md) | `(props: NavLinkProps, ...children: VNode[]) => VNode` | Reactive navigation link that automatically toggles the active CSS class. |
| [`Outlet`](./outlet.md) | `() => VNode` | Placeholder rendering matched nested route content in persistent layouts. |
| [`navigate`](./navigate.md) | `(to: string) => void` | Programmatically triggers client-side router navigation. |
| [`useParams`](./router-hooks.md) | `() => Signal<any>` | Returns a reactive signal with parameters extracted from route patterns. |
| [`useLocation`](./router-hooks.md) | `() => LocationInfo` | Returns accessors for current pathname, search query, and hash. |
| [`loadWasm`](./wasm.md) | `(url: string) => Promise<unknown>` | Fetches and instantiates a WebAssembly module with clean exports. |

## Core Concepts

- [Scoped CSS](./scoped-css.md): zero-configuration component styling using companion `.css` files.
- [WebAssembly](./wasm.md): build and consume high-performance native `.wasm` modules directly from `src/wasm/`.
- [Virtual DOM (`VNode`)](./vnode.md): opaque element representation with automatic compiler type inference.
- [Types and Errors](./types.md): structured representations for route properties, links, and errors.
