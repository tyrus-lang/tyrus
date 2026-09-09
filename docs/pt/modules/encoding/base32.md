---
title: Base32
description: Codificação de bytes em base32 canônica em maiúsculas, com padding e decodificação estrita.
---

# Base32

<SignatureBlock>base32.encode(bytes: u8[]): string</SignatureBlock>

<SignatureBlock>base32.decode(text: string): u8[] throws EncodingError</SignatureBlock>

Importe `base32` de `tyrus:encoding`. `encode(bytes)` produz a representação RFC 4648 base32 canônica em maiúsculas, usando o alfabeto `A`-`Z` e `2`-`7` com padding `=` obrigatório, de modo que todo resultado não vazio tenha comprimento divisível por 8. `decode(text)` reverte a codificação estritamente: somente a forma canônica é aceita.

```tyrus
import { base32 } from "tyrus:encoding";

const bytes: u8[] = [0x66, 0x6f, 0x6f, 0x62, 0x61, 0x72];
const encoded: string = base32.encode(bytes);
const decoded: u8[] = base32.decode(encoded);

print(encoded); // MZXW6YTBOI======
print(decoded); // [102, 111, 111, 98, 97, 114]
```

Um decoder estrito rejeita tudo que o codificador canônico não poderia ter produzido com `ERR_ENCODING_INVALID_BASE32`: letras minúsculas, caracteres fora do alfabeto `A`-`Z`/`2`-`7`, comprimento não divisível por 8, `=` no meio, contagem de padding que não corresponde ao resto de bytes, e bits finais que não eram zero na origem. Espaços nunca são ignorados. Variantes como Crockford Base32 ou base32 sem padding não fazem parte deste módulo.