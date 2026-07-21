---
title: hmac
description: Keyed-hash message authentication through tyrus:crypto.
---

# hmac

The `hmac` namespace provides HMAC functions for authenticated messaging.

```tyrus
import { hmac, encodeUtf8 } from "tyrus:crypto";

const data: u8[] = encodeUtf8("message");
const key: u8[] = encodeUtf8("secret-key");
const mac: u8[] = hmac.sha256(data, key);
```

## Functions

| Function | Signature |
|----------|-----------|
| `hmac.sha256` | `(string \| u8[], string \| u8[]) => u8[]` |
| `hmac.sha384` | `(string \| u8[], string \| u8[]) => u8[]` |
| `hmac.sha512` | `(string \| u8[], string \| u8[]) => u8[]` |

Both `data` and `key` accept `string | u8[]`. Temporary key copies controlled by the runtime are zeroized after use.

Use `timingSafeEqual` to verify HMACs in constant time.
