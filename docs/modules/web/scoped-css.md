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
1. Tags elements produced by the component with a stable attribute derived from its normalized project-relative module path, such as `data-tyr="tyr-src%2Fcomponents%2FHeader.tyr"`; this keeps components with the same basename distinct.
2. Prefixes every rule in the companion `.css` file with the component attribute selector.

For example, a selector written in `Header.css`:

```css
.nav-link:is(.primary, .active) {
    color: #4a90e2;
}

.brand {
    font-weight: 700;
}
```

Is transformed into:

```css
[data-tyr="tyr-src%2Fcomponents%2FHeader.tyr"] .nav-link:is(.primary, .active),
[data-tyr="tyr-src%2Fcomponents%2FHeader.tyr"].nav-link:is(.primary, .active) {
    color: #4a90e2;
}

[data-tyr="tyr-src%2Fcomponents%2FHeader.tyr"] .brand,
[data-tyr="tyr-src%2Fcomponents%2FHeader.tyr"].brand {
    font-weight: 700;
}
```

Selector lists are split only at top-level commas, so commas inside `:is()`, `:not()`, attribute selectors, strings, and comments remain intact. Grouping rules such as `@media`, `@supports`, `@container`, and `@layer` are scoped recursively. Each plain-identifier keyframe name is rewritten with a path-derived component prefix, and matching `animation` and `animation-name` references in that stylesheet are rewritten to the same name; quoted or escaped keyframe names are rejected. Animation references without a matching local keyframe remain unchanged. Declaration at-rules are preserved. Global selectors such as `html`, `body`, and `:root`, imports, namespaces, charset declarations, unknown at-rules, nested style rules, and brace-valued custom properties are rejected with a build error instead of being rewritten incorrectly; move those rules to the global `style.css` until supported.

These path-derived attributes prevent same-basename components from sharing selector scope. Styles defined for `Header` therefore do not leak to matching classes in another component.

## Unified Production Stylesheet

When building for production (`tyrus build`), all component stylesheets are bundled alongside your project's root `style.css` into a single, clean `dist/app.css` bundle.
