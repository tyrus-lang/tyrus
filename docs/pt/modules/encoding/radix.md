---
title: Radix
description: Formatação e análise de inteiros nas bases 2, 8, 10 e 16.
---

# Radix

<SignatureBlock>radix.format(value: i64, base: i32): string throws EncodingError</SignatureBlock>

<SignatureBlock>radix.parseI64(text: string, base: i32): i64 throws EncodingError</SignatureBlock>

<SignatureBlock>radix.parseU64(text: string, base: i32): u64 throws EncodingError</SignatureBlock>

Importe `radix` de `tyrus:encoding`. `format(value, base)` retorna o valor na base informada usando dígitos minúsculos, com `-` inicial para valores negativos e magnitude sem sinal. As únicas bases suportadas são 2, 8, 10 e 16; qualquer outra lança `EncodingError` com `ERR_ENCODING_INVALID_RADIX`. `parseI64` e `parseU64` revertem a formatação: aceitam somente dígitos minúsculos, rejeitam qualquer prefixo e nunca arredondam. `parseI64` permite um único `-` inicial, rejeita `+` e estoura com `ERR_ENCODING_INPUT_TOO_LARGE`; `parseU64` rejeita qualquer sinal.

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

`format` e `parse` são inversos exatos para todo valor representável: nenhum sinal é inventado, nenhum dígito é normalizado e cada base tem exatamente uma grafia canônica que faz round-trip. Dígitos em maiúsculas como `FF` são rejeitados, assim como qualquer base diferente de 2, 8, 10 ou 16.