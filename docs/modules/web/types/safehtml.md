---
title: Type SafeHtml
description: Opaque sanitized HTML accepted by unsafeRawHtml.
---

# SafeHtml

`SafeHtml` is an opaque native type for HTML that has passed through `sanitizeHtml` or `escapeHtmlToSafeHtml`. Ordinary `string` values cannot be passed to `unsafeRawHtml`, which makes the raw HTML sink explicit in both the type checker and code review.

```tyrus
import { SafeHtml, escapeHtmlToSafeHtml, sanitizeHtml, unsafeRawHtml } from "tyrus:web";

const sanitized: SafeHtml = sanitizeHtml("<strong>trusted formatting</strong>");
const escapedText: SafeHtml = escapeHtmlToSafeHtml("<script>this is text</script>");
const content = <section>{unsafeRawHtml(sanitized)}{unsafeRawHtml(escapedText)}</section>;
```

In browsers with Trusted Types, the constructors return a `TrustedHTML` value through the private `tyrus-web` policy. Content Security Policy deployments that restrict policy names must allow `tyrus-web` in the `trusted-types` directive. Without Trusted Types, the runtime returns a string while the Tyrus type system keeps the opaque boundary.

<!-- @include: ../../../../.fragments/modules/web/types/safehtml.md -->
