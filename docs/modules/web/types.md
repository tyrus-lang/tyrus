---
title: tyrus:web types
description: Types and error representations exported by tyrus:web.
---

# tyrus:web types

::: tip Types must be imported by name
Like all native modules in Tyrus, interfaces exported by `tyrus:web` must be imported explicitly by name when used in type annotations.
:::

## VNode

`VNode` represents a virtual DOM element, fragment, or component return value. See the dedicated [`VNode`](./vnode.md) documentation for details on its lifecycle and template integration.

## WebError

`WebError` represents a runtime error that occurred during DOM mounting, signal dispatch, or web application execution.

| Field | Type | Description |
|-------|------|-------------|
| `code` | `string` | Stable error identifier (such as `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Human-readable explanation of the failure. |

<!-- @include: ../../.fragments/modules/web/types/error.md -->
