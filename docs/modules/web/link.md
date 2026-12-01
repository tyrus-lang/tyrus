---
title: Link and NavLink
description: Declarative client-side Single Page Application navigation anchors.
---

# Link and NavLink

`Link` and `NavLink` render native anchor elements and intercept only unmodified, same-origin navigations. Modified clicks, external URLs, downloads, non-default targets, and same-page fragment navigation keep browser behavior. An `onClick` handler runs first and can prevent router navigation with `preventDefault()`. A `_blank` target automatically receives `rel="noopener"`, and a supplied `opener` token is removed.

<SignatureBlock label="Signature">Link(props: LinkProps, ...children: VNode[])
NavLink(props: NavLinkProps, ...children: VNode[])</SignatureBlock>

## Link

Use `<Link>` for standard client-side navigation. Native anchor attributes such as `target`, `rel`, `download`, `id`, `title`, and `aria-label` are forwarded to the rendered anchor:

```tyrus
import { Link } from "tyrus:web";

export const Footer = () => {
    return (
        <footer>
            <Link to="/privacy">Privacy Policy</Link>
            <Link to="/terms">Terms of Service</Link>
            <Link to="https://tyruslang.org/docs/" target="_blank" rel="noopener">Documentation</Link>
        </footer>
    );
};
```

## NavLink

`<NavLink>` detects whether its target matches the current route. By default, a path and its nested routes are active; set `exact={true}` to require an exact match. The active link receives the configured CSS class (defaults to `"active"`) and `aria-current="page"`, which is removed when the link becomes inactive.

```tyrus
import { NavLink } from "tyrus:web";

export const Navigation = () => {
    return (
        <nav class="nav-bar">
            <NavLink to="/" class="nav-item" exact={true}>Home</NavLink>
            <NavLink to="/signal" class="nav-item">Signals</NavLink>
            <NavLink to="/wasm" class="nav-item" activeClass="selected">WebAssembly</NavLink>
        </nav>
    );
};
```

## Props

### LinkProps

| Prop | Type | Description |
|------|------|-------------|
| `to` | `string` | Target route path (e.g. `"/signal"`). |
| `class` | `string?` | Optional CSS class name. |
| `className` | `string?` | Alias for `class`. |
| `target` | `string?` | Native anchor target; non-`_self` targets are not intercepted. |
| `rel` | `string?` | Native relationship attribute forwarded to the anchor. |
| `download` | `(string | bool)?` | Native download attribute; downloads are not intercepted. |
| `id` | `string?` | Native anchor identifier. |
| `title` | `string?` | Native anchor title. |
| `aria-label` | `string?` | Accessible name for the anchor. |
| `onClick` | `unknown?` | Optional click handler; call `preventDefault()` to cancel router navigation. |
| `prefetch` | `bool?` | Load a matching lazy route on pointer hover or keyboard focus when `true`; defaults to `false`. |

### NavLinkProps

| Prop | Type | Description |
|------|------|-------------|
| `to` | `string` | Target route path. |
| `class` | `string?` | Base CSS class name. |
| `className` | `string?` | Alias for `class`. |
| `activeClass` | `string?` | Custom CSS class applied when active (defaults to `"active"`). |
| `exact` | `bool?` | Require the current route to match `to` exactly. |
| `target` | `string?` | Native anchor target; non-`_self` targets are not intercepted. |
| `rel` | `string?` | Native relationship attribute forwarded to the anchor. |
| `download` | `(string | bool)?` | Native download attribute; downloads are not intercepted. |
| `id` | `string?` | Native anchor identifier. |
| `title` | `string?` | Native anchor title. |
| `aria-label` | `string?` | Accessible name for the anchor. |
| `aria-current` | `string?` | Value used while active; defaults to `"page"`. |
| `onClick` | `unknown?` | Optional click handler; call `preventDefault()` to cancel router navigation. |
| `prefetch` | `bool?` | Load a matching lazy route on pointer hover or keyboard focus when `true`; defaults to `false`. |
