---
title: rawHtml
description: Produce an unescaped HTML virtual DOM node.
---

# rawHtml

`rawHtml` bypasses automatic HTML string escaping and creates a virtual DOM node with raw HTML markup.

<SignatureBlock label="Signature">rawHtml(html: string): VNode</SignatureBlock>

Standard JSX text interpolations (`{expr}`) always sanitize and escape special characters (`<`, `>`, `&`, `"`) to prevent Cross-Site Scripting (XSS) vulnerabilities. `rawHtml` provides an explicit escape hatch when trusted, pre-rendered HTML must be inserted into the DOM.

## Usage

```tyrus
import { rawHtml } from "tyrus:web";

export const RenderedMarkdown = () => {
    const trustedHtml = "<strong>Bold</strong> text and <em>emphasis</em>";

    return (
        <div class="content-box">
            {rawHtml(trustedHtml)}
        </div>
    );
};
```

::: warning Security Notice
Never pass unvalidated user input directly to `rawHtml`. Doing so exposes your application to XSS attacks.
:::
