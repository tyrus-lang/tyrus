---
title: VNode
description: Virtual DOM node structure and component rendering in tyrus:web.
---

# VNode

`VNode` (Virtual DOM Node) represents a virtual element, text fragment, or component instance in `tyrus:web`. Whenever you write JSX or HTML tags in Tyrus code, the compiler produces a `VNode` value.

Function components return a `VNode`, which is then passed to [`mount`](./index.md) to render onto the real browser DOM.

## Internal Structure

`VNode` is intentionally an opaque type to application code. You construct `VNode` trees using standard JSX/HTML syntax or helpers like `unsafeRawHtml`, and pass them to `mount`.

Internally, the runtime and compiler represent a `VNode` with the following layout:

| Field | Type | Description |
|-------|------|-------------|
| `tag` | `string` | The HTML tag name (such as `"div"`, `"button"`, `"main"`), or a special marker for text and fragments. |
| `children` | `VNode[]?` | Optional list of nested child nodes. |

Because `VNode` is opaque, application code does not read or mutate its fields directly. This ensures the runtime reconciler and compiler can optimize virtual DOM diffing, attribute patching, and fine-grained signal subscriptions without leaking internal representations.

## Creating VNodes

### JSX Elements and Components

Every JSX element produces a `VNode`. Because the compiler automatically infers `VNode` for functions returning JSX elements or fragments, importing `VNode` or annotating `: VNode` explicitly is optional:

```tyrus
export const Card = () => {
    return (
        <article class="card">
            <h2>Title</h2>
            <p>Card body content</p>
        </article>
    );
};
```

### Fragments

When grouping sibling elements without inserting an extra wrapper tag, use fragment syntax `<>...</>`. Fragments also evaluate to `VNode`:

```tyrus
export const ListItems = () => {
    return (
        <>
            <li>First item</li>
            <li>Second item</li>
        </>
    );
};
```

### Raw HTML

When unescaped HTML must be injected into the virtual DOM tree, use `unsafeRawHtml`:

```tyrus
import { SafeHtml, sanitizeHtml, unsafeRawHtml } from "tyrus:web";

const safeHtml: SafeHtml = sanitizeHtml("<p>Trusted <strong>HTML</strong></p>");
const markup = unsafeRawHtml(safeHtml);
```

## Example

<!-- @include: ../../.fragments/modules/web/vnode/example.md -->
