---
title: JSX Accessibility Diagnostics
description: Compiler and editor warnings for common accessibility defects in JSX templates.
---

# JSX Accessibility Diagnostics

The compiler and Language Server report common accessibility problems in JSX templates as warnings. These checks help catch missing accessible names, broken local ID references, and pointer-only click handlers while keeping builds available for issues that need human judgment.

## Accessible names

Buttons and links with no visible text need an accessible name such as `aria-label` or `aria-labelledby`. Form controls need a label, `aria-label`, or `aria-labelledby`; labels can wrap a control or connect to its `id` with `for`.

```tyr
const Search = () => (
    <>
        <label for="query">Search</label>
        <input id="query" type="search" />
        <button aria-label="Clear search">Clear</button>
    </>
);
```

## ID references and keyboard interaction

Static `aria-labelledby`, `aria-describedby`, `aria-controls`, `aria-owns`, `aria-flowto`, `aria-details`, and `aria-errormessage` values are checked against IDs in the same JSX root. Static `label for` references are checked the same way. A native interactive element such as `button` or a link with `href` provides built-in keyboard behavior; a non-native element with `onClick` should also provide `onKeyDown` or `onKeyUp`.

```tyr
const openHelp = (): void => {};

const DialogTrigger = () => (
    <>
        <button aria-controls="help-panel" onClick={openHelp}>Help</button>
        <section id="help-panel" aria-labelledby="help-title">
            <h2 id="help-title">Help</h2>
        </section>
    </>
);
```

## Limits

These checks are conservative static analysis, not a complete WCAG audit. Dynamic ID expressions, IDs created outside the same JSX root, custom component semantics, visual contrast, focus order, and runtime-generated content require review or browser testing. The compiler does not invent text or IDs in Quick Fixes because those values depend on application intent. Use the warning range and `help:` suggestion to make the correction.
