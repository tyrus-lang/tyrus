---
title: Base64Url
description: Codificación de bytes en base64 segura para URLs, sin relleno, y decodificación estricta.
---

# Base64Url

<SignatureBlock>base64Url.encode(bytes: u8[]): string</SignatureBlock>

<SignatureBlock>base64Url.decode(text: string): u8[] throws EncodingError</SignatureBlock>

Importe `base64Url` de `tyrus:encoding`. `encode(bytes)` produce la representación base64 RFC 4648 segura para URLs, sustituyendo `+` por `-` y `/` por `_` y omitiendo el relleno `=`. El alfabeto no contiene caracteres que requieran percent-encoding en URLs o dentro de strings JSON, y la forma sin relleno sigue siendo la más corta. `decode(text)` invierte la codificación estrictamente: el relleno y los caracteres del alfabeto estándar se rechazan con `ERR_ENCODING_INVALID_BASE64`.

```tyrus
import { base64Url } from "tyrus:encoding";

const bytes: u8[] = [0xfb, 0xff, 0x00, 0xde, 0xad];
const encoded: string = base64Url.encode(bytes);
const decoded: u8[] = base64Url.decode(encoded);

print(encoded); // -_8A3q0
print(decoded); // [251, 255, 0, 222, 173]
```

Como se omite el relleno, la longitud de una entrada válida nunca es 1 módulo 4; cualquier otra longitud se rechaza. A diferencia del alfabeto estándar, la variante segura para URLs no es autodelimitante, por lo que `encode` y `decode` son inversos exactos entre sí y nunca aceptan entrada con `=`.