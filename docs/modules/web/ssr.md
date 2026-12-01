---
title: Static HTML Serialization
description: Serialize a tyrus:web virtual DOM tree to a static HTML string with renderToString.
---

# Static HTML Serialization

`renderToString` synchronously serializes a virtual DOM tree into an HTML string. It is useful for snapshots, headless tests, and generating static fragments when the caller already owns the surrounding document response. It is not a server-rendering or hydration system: it does not integrate with `tyrus:http`, await resources, emit hydration markers, or attach behavior to existing DOM nodes.

<SignatureBlock label="Signature">renderToString(vnode: VNode) -&gt; string</SignatureBlock>

## Usage

Pass any VNode or component tree directly to `renderToString`:

```tyrus
import { renderToString } from "tyrus:web";

interface HeaderProps {
    title: string;
}

export const PageHeader = (props: HeaderProps) => {
    return (
        <header class="app-header">
            <h1>{props.title}</h1>
            <p>Static HTML fragment</p>
        </header>
    );
};

export const generateHtml = (): string => {
    return renderToString(<PageHeader title="Welcome to Tyrus" />);
};
```

## Behavior and limits

1. **Tag and Void Element Formatting**: correctly produces self-closing tags for void elements (`<input>`, `<img>`, `<hr>`) and closing tags for container elements.
2. **Attribute and Text Escaping**: protects against injection attacks by escaping dynamic attribute values and textual content.
3. **Synchronous Control Flow Evaluation**: evaluates `<Show>`, `<For>`, `<Switch>`, `<Match>`, and `<ErrorBoundary>` against their current values. `<Suspense>` serializes its children immediately and does not wait for pending resources.
4. **No Browser Dependency for Serialization**: the serializer itself does not require a DOM, but browser lifecycle and hydration behavior are outside this API.

## API Reference

| Function | Signature | Description |
|----------|-----------|-------------|
| `renderToString` | `(vnode: VNode) => string` | Synchronously serializes a virtual DOM component tree into an HTML string without server request handling or hydration. |
