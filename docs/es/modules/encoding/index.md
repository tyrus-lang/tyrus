---
title: Encoding
description: Conversión explícita de UTF-8 y UTF-16.
---

# Encoding

`tyrus:encoding` mantiene `string` en UTF-8 y expone conversión explícita en los límites de datos. Importe `utf8` para bytes UTF-8 y `utf16` para unidades UTF-16 o secuencias de bytes little-endian y big-endian. Los decodificadores estrictos lanzan `EncodingError`; `decodeLossy`, `decodeLELossy` y `decodeBELossy` sustituyen entrada no válida por U+FFFD.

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

`utf16.decode(units: u16[])` usa unidades UTF-16 independientes del host. `decodeLE` y `decodeBE` requieren una longitud de bytes par. Use las variantes lossy solo cuando se pretenda sustituir entrada no válida.
