---
title: Hexadecimal
description: Codificación hexadecimal de bytes en minúsculas y decodificación estricta.
---

# Hexadecimal

<SignatureBlock>hex.encode(bytes: u8[]): string</SignatureBlock>

<SignatureBlock>hex.decode(text: string): u8[] throws EncodingError</SignatureBlock>

Importe `hex` de `tyrus:encoding`. `encode(bytes)` produce la representación hexadecimal canónica en minúsculas del array de bytes, sin prefijo `0x`. `decode(text)` acepta solo pares completos de dígitos ASCII hexadecimales; longitud impar, prefijo `0x`, espacios y caracteres no válidos lanzan `EncodingError`. El decodificador acepta solo el alfabeto canónico en minúsculas, por lo que los dígitos en mayúsculas se rechazan en lugar de normalizarse silenciosamente.

```tyrus
import { hex } from "tyrus:encoding";

const bytes: u8[] = [0xde, 0xad, 0xbe, 0xef];
const encoded: string = hex.encode(bytes);
const decoded: u8[] = hex.decode(encoded);

print(encoded); // deadbeef
print(decoded); // [222, 173, 190, 239]
```

Cada par de dígitos hexadecimales nombra exactamente un byte, de modo que el resultado no lleva endianness: es la grafía directa en base 16 de un array de bytes.