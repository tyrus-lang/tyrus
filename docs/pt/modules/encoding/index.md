---
title: Encoding
description: Conversão explícita de UTF-8 e UTF-16.
---

# Encoding

`tyrus:encoding` mantém `string` em UTF-8 e expõe conversão explícita nos limites de dados. Importe `utf8` para bytes UTF-8 e `utf16` para unidades UTF-16 ou sequências de bytes little-endian e big-endian. Os decoders estritos lançam `EncodingError`; `decodeLossy`, `decodeLELossy` e `decodeBELossy` substituem entrada inválida por U+FFFD.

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

`utf16.decode(units: u16[])` usa unidades UTF-16 independentes do host. `decodeLE` e `decodeBE` exigem comprimento par de bytes. Use as variantes lossy somente quando a substituição de entrada inválida for intencional.
