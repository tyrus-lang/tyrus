---
title: clipboardRead
description: Read the system clipboard's current text through the native tyrus:os module.
---

# clipboardRead

`clipboardRead` reads the system clipboard's current text.

<!-- @include: ../../.fragments/modules/os/usage-clipboard-read.md -->

## Signature

<SignatureBlock>clipboardRead(): string?</SignatureBlock>

Returns absent — not an error — if the clipboard is empty, holds non-text content (an image, a file list), or cannot be reached (no clipboard service, e.g. a headless machine). See [`clipboardWrite`](./clipboard-write.md) for a related X11-specific timing caveat when reading back a value this same program just wrote.
