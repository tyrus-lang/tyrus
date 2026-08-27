---
title: Encoding
description: Explicit UTF-8 and UTF-16 conversion.
---

# Encoding

`tyrus:encoding` keeps `string` in UTF-8 and exposes explicit conversion at data boundaries. Import `utf8` for UTF-8 bytes and `utf16` for UTF-16 code units or little-endian and big-endian byte sequences. Strict decoders throw `EncodingError`; `decodeLossy`, `decodeLELossy`, and `decodeBELossy` replace malformed input with U+FFFD.

```tyrus
import { utf8, utf16 } from "tyrus:encoding";

const text: string = "A😀";
const utf8Bytes: u8[] = utf8.encode(text);
const utf16Units: u16[] = utf16.encode(text);
const windowsBytes: u8[] = utf16.encodeLE(text);

console.log(utf8.decode(utf8Bytes));
console.log(utf16.decode(utf16Units));
console.log(utf16.decodeLE(windowsBytes));
```

`utf16.decode(units: u16[])` uses host-independent UTF-16 code units. `decodeLE` and `decodeBE` require an even byte length. Use the lossy variants only when replacement of malformed data is intended.
