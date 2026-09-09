---
title: Hexadecimal
description: Canonical lowercase hexadecimal byte encoding and strict decoding.
---

# Hexadecimal

<SignatureBlock>hex.encode(bytes: u8[]): string</SignatureBlock>

<SignatureBlock>hex.decode(text: string): u8[] throws EncodingError</SignatureBlock>

Import `hex` from `tyrus:encoding`. `encode(bytes)` produces the canonical lowercase hexadecimal representation of the byte array, without an `0x` prefix. `decode(text)` accepts only complete pairs of ASCII hexadecimal digits; odd length, an `0x` prefix, whitespace, and invalid characters throw `EncodingError`. The decoder accepts only the lowercase canonical alphabet, so uppercase digits are rejected instead of silently normalized.

```tyrus
import { hex } from "tyrus:encoding";

const bytes: u8[] = [0xde, 0xad, 0xbe, 0xef];
const encoded: string = hex.encode(bytes);
const decoded: u8[] = hex.decode(encoded);

print(encoded); // deadbeef
print(decoded); // [222, 173, 190, 239]
```

Each pair of hexadecimal digits names exactly one byte, so the result carries no endianness: it is the direct base-16 spelling of a byte array.