---
title: Encoding
description: Conversión explícita de UTF-8 y UTF-16.
---

# Encoding

`tyrus:encoding` mantiene `string` en UTF-8 y expone conversión explícita en los límites de datos. Importe `utf8` para bytes UTF-8 y `utf16` para unidades UTF-16 o secuencias de bytes little-endian y big-endian. Los decodificadores estrictos lanzan `EncodingError`; `decodeLossy`, `decodeLELossy` y `decodeBELossy` sustituyen entrada no válida por U+FFFD.

## API

- [UTF-8](./utf8): `encode`, `decode` estricto y `decodeLossy` de recuperación.
- [UTF-16](./utf16): unidades de código, orden de bytes LE/BE explícito, decodificadores estrictos y decodificadores lossy.
- [EncodingError](./errors): el error lanzado por los decodificadores estrictos.
