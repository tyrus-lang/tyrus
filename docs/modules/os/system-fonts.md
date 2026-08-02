---
title: systemFonts
description: List the fonts installed on the system through the native tyrus:os module.
---

# systemFonts

`systemFonts` lists the fonts installed on the system.

<!-- @include: ../../.fragments/modules/os/usage-system-fonts.md -->

## Signature

```tyrus
systemFonts(): FontInfo[]
```

Returns one [`FontInfo`](./types.md#fontinfo) per font face — a family with regular/bold/italic/bold-italic variants contributes one entry per variant, not one per family.

::: tip An empty array is a valid outcome
A headless machine can plausibly have zero fonts installed — that is not an error condition.
:::
