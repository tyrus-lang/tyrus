---
title: clipboardWrite
description: Write text to the system clipboard through the native tyrus:os module.
---

# clipboardWrite

`clipboardWrite` writes `text` to the system clipboard, replacing whatever was there.

<SignatureBlock label="Signature">clipboardWrite(text: string): void</SignatureBlock>



<!-- @include: ../../.fragments/modules/os/usage-clipboard-write.md -->
::: tip No clipboard, no error
On a headless machine (a CI runner, a container, a server with no display session) this is a silent no-op rather than an error, there is no clipboard service to write to.
:::

::: warning X11: the write is not necessarily durable yet when this call returns
On Linux under X11 (unlike Wayland, macOS, or Windows), the clipboard is not centrally stored by the OS, the writing program itself keeps serving the content on request, handing that duty off to a short-lived background process once it exits. Reading it back immediately afterward, in the same program, can transiently see it as absent before that handoff finishes. A real paste (a human pressing a key a moment later) is never fast enough to hit this; only an automated write-then-read in the same instant is.
:::
