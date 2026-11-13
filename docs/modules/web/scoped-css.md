---
title: Scoped CSS
description: Zero-config component-level scoped styling in Tyrus Web.
---

# Scoped CSS

Tyrus Web provides automatic scoped styling for components without requiring bundler plugins, CSS modules, or manual import statements.

## Sibling Convention

To scope styles to a component, place a `.css` file in the same directory and with the same basename as your `.tyr` component:

```text
src/
  components/
    Header.tyr
    Header.css
    Counter.tyr
    Counter.css
```

You do not need to write `import "./Header.css"` in your component, nor `@import` it in `style.css`. `tyrus build` automatically discovers and links them.

## Selector Isolation

During compilation, the Tyrus compiler:
1. Tags elements produced by the component with a unique attribute `data-tyr="<Component>"`.
2. Prefixes every rule in the companion `.css` file with the component attribute selector.

For example, a selector written in `Header.css`:

```css
.nav-link {
    color: #4a90e2;
}

.brand {
    font-weight: 700;
}
```

Is transformed into:

```css
[data-tyr="Header"] .nav-link,
[data-tyr="Header"].nav-link {
    color: #4a90e2;
}

[data-tyr="Header"] .brand,
[data-tyr="Header"].brand {
    font-weight: 700;
}
```

This guarantees that styles defined for `Header` never leak to or collide with identically-named classes in other components.

## Unified Production Stylesheet

When building for production (`tyrus build`), all component stylesheets are bundled alongside your project's root `style.css` into a single, clean `dist/app.css` bundle.
