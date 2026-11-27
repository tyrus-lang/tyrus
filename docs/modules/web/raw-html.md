---
title: unsafeRawHtml
description: Produce an unescaped HTML virtual DOM node through an explicitly unsafe API.
---

# unsafeRawHtml

`unsafeRawHtml` bypasses automatic HTML string escaping and creates a virtual DOM node with raw HTML markup. It accepts only the opaque `SafeHtml` type, which can be produced by the allowlist sanitizer or by escaping plain text.

<SignatureBlock label="Signature">unsafeRawHtml(html: SafeHtml): VNode</SignatureBlock>
<SignatureBlock label="Sanitizer">sanitizeHtml(html: string): SafeHtml</SignatureBlock>
<SignatureBlock label="Escaped text">escapeHtmlToSafeHtml(text: string): SafeHtml</SignatureBlock>

Standard JSX text interpolations (`{expr}`) always escape special characters (`<`, `>`, `&`, `"`) to prevent Cross-Site Scripting (XSS) vulnerabilities. `sanitizeHtml` parses markup and copies only an allowlist of text-formatting elements and attributes. It removes executable elements, event-handler attributes, inline styles, unsupported elements, and unsafe URL schemes. Unsupported non-executable elements are unwrapped while their text and safe descendants are retained. `escapeHtmlToSafeHtml` encodes markup characters so the input is rendered as text.

## Usage

```tyrus
import { SafeHtml, escapeHtmlToSafeHtml, sanitizeHtml, unsafeRawHtml } from "tyrus:web";

export const RenderedMarkdown = () => {
    const untrustedHtml = "<strong>Bold</strong> text <img src=x onerror=alert(1)> <a href='javascript:alert(1)'>link</a>";
    const safeHtml: SafeHtml = sanitizeHtml(untrustedHtml);
    const safeText = escapeHtmlToSafeHtml("<script>shown as text</script>");

    return (
        <div class="content-box">
            {unsafeRawHtml(safeHtml)}{unsafeRawHtml(safeText)}
        </div>
    );
};
```

::: warning Security Notice
`sanitizeHtml` uses a conservative allowlist, so it may remove formatting or attributes your content requires. Review the supported elements and attributes for your use case. The type checker rejects ordinary strings passed to `unsafeRawHtml`. In browsers with Trusted Types, sanitized and escaped content is wrapped by the private `tyrus-web` policy; a Content Security Policy `trusted-types` directive must allow that policy name. Without Trusted Types, `SafeHtml` remains an opaque compile-time type and the runtime value is a string.
:::
