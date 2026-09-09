---
title: Radix
description: Formato y análisis de enteros en las bases 2, 8, 10 y 16.
---

# Radix

<SignatureBlock>radix.format(value: i64, base: i32): string throws EncodingError</SignatureBlock>

<SignatureBlock>radix.parseI64(text: string, base: i32): i64 throws EncodingError</SignatureBlock>

<SignatureBlock>radix.parseU64(text: string, base: i32): u64 throws EncodingError</SignatureBlock>

Importe `radix` de `tyrus:encoding`. `format(value, base)` devuelve el valor en la base indicada usando dígitos en minúsculas, con `-` inicial para valores negativos y magnitud sin signo. Las únicas bases admitidas son 2, 8, 10 y 16; cualquier otra lanza `EncodingError` con `ERR_ENCODING_INVALID_RADIX`. `parseI64` y `parseU64` invierten el formato: aceptan solo dígitos en minúsculas, rechazan cualquier prefijo y nunca redondean. `parseI64` admite un único `-` inicial, rechaza `+` y se desborda con `ERR_ENCODING_INPUT_TOO_LARGE`; `parseU64` rechaza cualquier signo.

```tyrus
import { radix, EncodingError } from "tyrus:encoding";

const hex: string = radix.format(255, 16);
const parsed: i64 = radix.parseI64("-ff", 16);

print(hex); // ff
print(radix.format(255, 2)); // 11111111
print(radix.format(-255, 8)); // -377
print(parsed); // -255
print(radix.parseI64("255", 10)); // 255

try {
    radix.parseU64("-1", 10);
} catch (error: EncodingError) {
    print(error.code); // ERR_ENCODING_INVALID_RADIX
}
```

`format` y `parse` son inversos exactos para todo valor representable: no se inventa ningún signo, no se normaliza ningún dígito y cada base tiene exactamente una grafía canónica que hace round-trip. Los dígitos en mayúsculas como `FF` se rechazan, igual que cualquier base distinta de 2, 8, 10 o 16.