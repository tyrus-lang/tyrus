---
title: styleText
description: ANSI text styling through the native tyrus:utils module.
---

# styleText

`styleText` wraps text in ANSI escape sequences for terminal output.

```tyrus
import { styleText } from "tyrus:utils";

console.error(styleText("green", "created"));
console.error(styleText(["bold", "cyan"], "tyrus"));
console.error(styleText.bold.red("failed"));
```

## Signature

<SignatureBlock>styleText(format, text): string</SignatureBlock>

The compiler recognizes multiple call shapes. Style names must be string literals or static style members so invalid styles are reported at compile time.

::: warning Use stderr for terminal chrome
Styled status messages should usually go to stderr. Keep stdout for normal data output.
:::
