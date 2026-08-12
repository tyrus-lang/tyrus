---
title: timingSafeEqual
description: Constant-time comparison for equal-length data through tyrus:crypto.
---

# timingSafeEqual

`timingSafeEqual` compares equal-length data in constant time to prevent timing side-channel attacks.

```tyrus
import { timingSafeEqual } from "tyrus:crypto";

const a: u8[] = encodeUtf8("secret");
const b: u8[] = encodeUtf8("secret");
const equal: boolean = timingSafeEqual(a, b);
```

## Signature

<SignatureBlock>timingSafeEqual(a: string | u8[], b: string | u8[]): boolean</SignatureBlock>

Different lengths return `false` immediately; the function does not conceal data length.
