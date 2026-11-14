---
title: Server-Side Rendering
description: Render virtual DOM component trees to static HTML strings with renderToString in tyrus:web.
---

# Server-Side Rendering (SSR)

`renderToString` transforms virtual DOM trees, reactive components, and flow controls into static HTML strings. It can be used for server-side generation, pre-rendering, search engine optimization (SEO), or headless testing.

<SignatureBlock label="Signature">renderToString(vnode: VNode) -&gt; string</SignatureBlock>

## Usage

Pass any VNode or component tree directly to `renderToString`:

```tyrus
import { renderToString, VNode } from "tyrus:web";

interface HeaderProps {
    title: string;
}

export const PageHeader = (props: HeaderProps): VNode => {
    return (
        <header class="app-header">
            <h1>{props.title}</h1>
            <p>Static server-rendered layout</p>
        </header>
    );
};

export const generateHtml = (): string => {
    return renderToString(<PageHeader title="Welcome to Tyrus" />);
};
```

## Features

1. **Tag and Void Element Formatting**: correctly produces self-closing tags for void elements (`<input>`, `<img>`, `<hr>`) and closing tags for container elements.
2. **Attribute and Text Escaping**: protects against injection attacks by escaping dynamic attribute values and textual content.
3. **Control Flow Evaluation**: resolves `<Show>`, `<For>`, `<Switch>`, `<Match>`, `<ErrorBoundary>`, and `<Suspense>` components to their immediate rendered representations.
4. **Zero Browser Dependency**: executes in headless server environments, CLI pipelines, and browser runtime targets.

## API Reference

| Function | Signature | Description |
|----------|-----------|-------------|
| `renderToString` | `(vnode: VNode) => string` | Serializes a virtual DOM component tree into an HTML string. |
