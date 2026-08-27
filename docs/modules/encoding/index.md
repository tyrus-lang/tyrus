---
title: Encoding
description: Explicit UTF-8 and UTF-16 conversion.
---

# Encoding

`tyrus:encoding` keeps `string` in UTF-8 and exposes explicit conversion at data boundaries. Import `utf8` for UTF-8 bytes and `utf16` for UTF-16 code units or little-endian and big-endian byte sequences. Strict decoders throw `EncodingError`; `decodeLossy`, `decodeLELossy`, and `decodeBELossy` replace malformed input with U+FFFD.

## API

- [UTF-8](./utf8): `encode`, strict `decode`, and recovery `decodeLossy`.
- [UTF-16](./utf16): code units, explicit LE/BE byte order, strict decoders, and lossy decoders.
- [EncodingError](./errors): the error thrown by strict decoders.
