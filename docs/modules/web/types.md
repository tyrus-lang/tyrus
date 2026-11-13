---
title: tyrus:web types
description: Types and error representations exported by tyrus:web.
---

# tyrus:web types

::: tip Types must be imported by name
Like all native modules in Tyrus, interfaces exported by `tyrus:web` must be imported explicitly by name when used in type annotations.
:::

## VNode

`VNode` represents an opaque virtual DOM element, fragment, or component return value. See the dedicated [`VNode`](./vnode.md) documentation for details on its lifecycle and template integration.

## RouteProps

Properties passed to [`Route`](./route.md) and received by route page components:

| Field | Type | Description |
|-------|------|-------------|
| `path` | `string` | The URL pattern to match. |
| `component` | `unknown?` | Optional component function to render. |
| `element` | `unknown?` | Optional JSX element to render. |
| `params` | `unknown?` | Dynamic parameters extracted from the URL. |

## LinkProps

Properties accepted by [`Link`](./link.md):

| Field | Type | Description |
|-------|------|-------------|
| `to` | `string` | Target destination path. |
| `class` | `string?` | Optional CSS class name. |

## NavLinkProps

Properties accepted by [`NavLink`](./link.md):

| Field | Type | Description |
|-------|------|-------------|
| `to` | `string` | Target destination path. |
| `class` | `string?` | Base CSS class name. |
| `activeClass` | `string?` | Class name applied when the route is active (defaults to `"active"`). |

## WebError

`WebError` represents a runtime error that occurred during DOM mounting, signal dispatch, or web application execution.

| Field | Type | Description |
|-------|------|-------------|
| `code` | `string` | Stable error identifier (such as `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Human-readable explanation of the failure. |
