---
title: Link and NavLink
description: Declarative client-side Single Page Application navigation anchors.
---

# Link and NavLink

`Link` and `NavLink` render navigation anchor elements that intercept user clicks and trigger instant client-side routing without triggering a full page refresh.

<SignatureBlock label="Signature">Link(props: LinkProps, ...children: VNode[]): VNode
NavLink(props: NavLinkProps, ...children: VNode[]): VNode</SignatureBlock>

## Link

Use `<Link>` for standard client-side navigation:

```tyrus
import { Link } from "tyrus:web";

export const Footer = () => {
    return (
        <footer>
            <Link to="/privacy">Privacy Policy</Link>
            <Link to="/terms">Terms of Service</Link>
        </footer>
    );
};
```

## NavLink

`<NavLink>` is a specialized navigation link that automatically detects whether its target destination matches the current active route. When active, it automatically appends the active CSS class (defaults to `"active"`).

```tyrus
import { NavLink } from "tyrus:web";

export const Navigation = () => {
    return (
        <nav class="nav-bar">
            <NavLink to="/" class="nav-item">Home</NavLink>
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

### NavLinkProps

| Prop | Type | Description |
|------|------|-------------|
| `to` | `string` | Target route path. |
| `class` | `string?` | Base CSS class name. |
| `activeClass` | `string?` | Custom CSS class applied when active (defaults to `"active"`). |
