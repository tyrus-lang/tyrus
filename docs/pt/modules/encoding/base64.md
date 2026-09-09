---
title: Base64
description: Codificação de bytes em base64 padrão com decodificação canônica e padding.
---

# Base64

<SignatureBlock>base64.encode(bytes: u8[]): string</SignatureBlock>

<SignatureBlock>base64.decode(text: string): u8[] throws EncodingError</SignatureBlock>

Importe `base64` de `tyrus:encoding`. `encode(bytes)` produz a representação base64 padrão RFC 4648 do array de bytes, usando o alfabeto `+/` e padding `=` obrigatório, de modo que todo resultado não vazio tenha comprimento divisível por 4. `decode(text)` reverte a codificação estritamente: somente a forma canônica é aceita.

```tyrus
import { base64 } from "tyrus:encoding";

const bytes: u8[] = [0xde, 0xad, 0xbe, 0xef, 0x61, 0x62];
const encoded: string = base64.encode(bytes);
const decoded: u8[] = base64.decode(encoded);

print(encoded); // 3q2+72Fi
print(decoded); // [222, 173, 190, 239, 97, 98]
```

Um decoder estrito rejeita tudo que o codificador canônico não poderia ter produzido com `ERR_ENCODING_INVALID_BASE64`: caracteres fora do alfabeto `+/`, padding no meio, comprimento não divisível por 4, `=` quando o resto espera um (para 2 bytes) ou dois (para 1 byte), e bits finais que não eram zero na origem. Espaços nunca são ignorados.