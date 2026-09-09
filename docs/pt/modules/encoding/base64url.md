---
title: Base64Url
description: Codificação de bytes em base64 segura para URLs, sem padding, e decodificação estrita.
---

# Base64Url

<SignatureBlock>base64Url.encode(bytes: u8[]): string</SignatureBlock>

<SignatureBlock>base64Url.decode(text: string): u8[] throws EncodingError</SignatureBlock>

Importe `base64Url` de `tyrus:encoding`. `encode(bytes)` produz a representação base64 RFC 4648 segura para URLs, substituindo `+` por `-` e `/` por `_` e omitindo o padding `=`. O alfabeto não contém caracteres que exijam percent-encoding em URLs ou dentro de strings JSON, e a forma sem padding permanece a mais curta possível. `decode(text)` reverte a codificação estritamente: padding e caracteres do alfabeto padrão são rejeitados com `ERR_ENCODING_INVALID_BASE64`.

```tyrus
import { base64Url } from "tyrus:encoding";

const bytes: u8[] = [0xfb, 0xff, 0x00, 0xde, 0xad];
const encoded: string = base64Url.encode(bytes);
const decoded: u8[] = base64Url.decode(encoded);

print(encoded); // -_8A3q0
print(decoded); // [251, 255, 0, 222, 173]
```

Como o padding é omitido, o comprimento de uma entrada válida nunca é 1 módulo 4; qualquer outro comprimento é rejeitado. Diferente do alfabeto padrão, a variante segura para URLs não é autodelimitadora, por isso `encode` e `decode` são inversos exatos um do outro e nunca aceitam entrada com `=`.