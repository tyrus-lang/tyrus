---
title: timingSafeEqual
description: Constant-time comparison for equal-length data through tyrus:crypto.
---

# timingSafeEqual

`timingSafeEqual` compares equal-length data in constant time to prevent timing side-channel attacks.

<SignatureBlock>timingSafeEqual(a: string | u8[], b: string | u8[]): boolean</SignatureBlock>



```tyrus
import { timingSafeEqual } from "tyrus:crypto";
import { utf8 } from "tyrus:encoding";

const a: u8[] = utf8.encode("secret");
const b: u8[] = utf8.encode("secret");
const equal: boolean = timingSafeEqual(a, b);
```
Different lengths return `false` immediately; the function does not conceal data length.
