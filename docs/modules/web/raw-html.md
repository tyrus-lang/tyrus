---
title: unsafeRawHtml
description: Produce an unescaped HTML virtual DOM node through an explicitly unsafe API.
---

# unsafeRawHtml

`unsafeRawHtml` bypasses automatic HTML string escaping and creates a virtual DOM node with raw HTML markup. The `unsafe` prefix marks an HTML injection boundary: the function accepts any string and does not verify that it is sanitized. Pass content through `sanitizeHtml` first when it can contain untrusted or externally supplied text.

<SignatureBlock label="Signature">unsafeRawHtml(html: string): VNode</SignatureBlock>
<SignatureBlock label="Sanitizer">sanitizeHtml(html: string): string</SignatureBlock>

Standard JSX text interpolations (`{expr}`) always escape special characters (`<`, `>`, `&`, `"`) to prevent Cross-Site Scripting (XSS) vulnerabilities. `sanitizeHtml` parses markup and copies only an allowlist of text-formatting elements and attributes. It removes executable elements, event-handler attributes, inline styles, unsupported elements, and unsafe URL schemes. Unsupported non-executable elements are unwrapped while their text and safe descendants are retained.

## Usage

```tyrus
import { sanitizeHtml, unsafeRawHtml } from "tyrus:web";

export const RenderedMarkdown = () => {
    const untrustedHtml = "<strong>Bold</strong> text <img src=x onerror=alert(1)> <a href='javascript:alert(1)'>link</a>";
    const safeHtml = sanitizeHtml(untrustedHtml);

    return (
        <div class="content-box">
            {unsafeRawHtml(safeHtml)}
        </div>
    );
};
```

::: warning Security Notice
`sanitizeHtml` uses a conservative allowlist, so it may remove formatting or attributes your content requires. Review the supported elements and attributes for your use case. Never pass untrusted content directly to `unsafeRawHtml`; use `sanitizeHtml` first. Sanitization remains the caller's responsibility because the compiler currently represents sanitized and ordinary strings with the same type.
:::
