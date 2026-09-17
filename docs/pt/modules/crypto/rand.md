---
title: rand
description: Geração aleatória criptograficamente segura através de tyrus:crypto.
---

# rand

O namespace `rand` fornece geração de valores aleatórios criptograficamente seguros.

<!-- @include: ../../../.fragments/modules/crypto/rand/rand.md -->

## Funções

| Função | Assinatura | Descrição |
|--------|-----------|-----------|
| `rand.randomBytes` | `(u32) => u8[]` | Bytes CSPRNG (limitado a 16 MiB por chamada) |
| `rand.randomInt` | `(i64, i64) => i64` | Inteiro aleatório, inclusivo, rejeita `min > max` |
| `rand.randomFloat` | `() => f64` | Float aleatório em `[0, 1)` |
| `rand.uuidv4` | `() => string` | UUID aleatório |
| `rand.uuidv7` | `() => string` | UUID ordenado por tempo |
| `rand.ulid` | `() => string` | ULID monotônico |

`rand.ulid()` usa um gerador sincronizado global ao processo para permanecer estritamente monotônico em chamadas consecutivas.
