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

Selector lists are split only at top-level commas, so commas inside `:is()`, `:not()`, attribute selectors, strings, and comments remain intact. Nested style rules support `&` to refer to the parent selector and implicit descendant nesting when `&` is omitted; nested selector lists expand against each parent selector. Nested grouping rules such as `@media`, `@supports`, `@container`, `@layer`, and `@starting-style` keep the parent scope. Nesting is limited to 64 levels and 4,096 expanded selectors per rule to bound build work. Grouping rules at the stylesheet root are also scoped recursively. Each plain-identifier keyframe name is rewritten with a path-derived component prefix, and matching `animation` and `animation-name` references in that stylesheet are rewritten to the same name; quoted or escaped keyframe names are rejected. Animation references without a matching local keyframe remain unchanged. CSS comments around an `animation` or `animation-name` property, including comments containing colons, do not interfere with keyframe rewriting and remain in the emitted stylesheet. Declaration at-rules are preserved. Balanced brace blocks in custom property values are preserved, including nested blocks and semicolons. Global selectors such as `html`, `body`, and `:root`, imports, namespaces, charset declarations, unknown at-rules, and nested declaration at-rules are rejected with a build error instead of being rewritten incorrectly; move those rules to the global `style.css` until supported.

These path-derived attributes prevent same-basename components from sharing selector scope. Styles defined for `Header` therefore do not leak to matching classes in another component.

## Nested Selectors

Use `&` to include the complete parent selector. Without `&`, a nested selector targets a descendant. Tyrus expands these rules during the build, so the emitted stylesheet does not depend on native browser CSS nesting support:

```css
.card {
    color: #1f2937;

    &:hover {
        color: #111827;
    }

    .title {
        font-weight: 700;
    }

    @media (max-width: 40rem) {
        & .icon {
            display: none;
        }
    }
}
```

The compiler limits nesting to 64 levels and 4,096 expanded selectors per rule. `@starting-style` is treated as a grouping rule and its selectors receive the component scope at the stylesheet root or inside a component rule. Declaration at-rules remain unsupported inside component rules; root-level declaration at-rules such as `@font-face` are preserved.

## Unified Production Stylesheet

When building for production (`tyrus build`), all component stylesheets are bundled alongside your project's root `style.css` into a single, clean `dist/app.css` bundle.
