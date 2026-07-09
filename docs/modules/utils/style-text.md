---
title: styleText
description: ANSI text styling through the native rsts:utils module.
---

# styleText

`styleText` wraps text in ANSI escape sequences for terminal output.

```rsts
import { styleText } from "rsts:utils";

console.error(styleText("green", "created"));
console.error(styleText(["bold", "cyan"], "rsts"));
console.error(styleText.bold.red("failed"));
```

## Signature

```typescript
styleText(format, text): string
```

The compiler recognizes multiple call shapes. Style names must be string literals or static style members so invalid styles are reported at compile time.

::: warning Use stderr for terminal chrome
Styled status messages should usually go to stderr. Keep stdout for normal data output.
:::
