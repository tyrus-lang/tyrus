---
title: encodeUtf8 / decodeUtf8
description: UTF-8 encoding and decoding through tyrus:crypto.
---

# encodeUtf8 / decodeUtf8

`encodeUtf8` converts a string to UTF-8 bytes. `decodeUtf8` converts UTF-8 bytes back to a string and rejects invalid sequences with `ERR_CRYPTO_INVALID_UTF8`.

```tyrus
import { encodeUtf8, decodeUtf8 } from "tyrus:crypto";

const bytes: u8[] = encodeUtf8("hello world");
const text: string = decodeUtf8(bytes);
```

## Signatures

<SignatureBlock>encodeUtf8(s: string): u8[]</SignatureBlock>

<SignatureBlock>decodeUtf8(bytes: u8[]): string</SignatureBlock>

::: warning Input limit
General crypto inputs are limited to 64 MiB.
:::
