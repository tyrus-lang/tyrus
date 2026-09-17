---
title: rand
description: Generación aleatoria criptográficamente segura a través de tyrus:crypto.
---

# rand

El namespace `rand` proporciona generación de valores aleatorios criptográficamente seguros.

<!-- @include: ../../../.fragments/modules/crypto/rand/rand.md -->

## Funciones

| Función | Firma | Descripción |
|---------|-------|-------------|
| `rand.randomBytes` | `(u32) => u8[]` | Bytes CSPRNG (limitado a 16 MiB por llamada) |
| `rand.randomInt` | `(i64, i64) => i64` | Entero aleatorio, inclusivo, rechaza `min > max` |
| `rand.randomFloat` | `() => f64` | Float aleatorio en `[0, 1)` |
| `rand.uuidv4` | `() => string` | UUID aleatorio |
| `rand.uuidv7` | `() => string` | UUID ordenado por tiempo |
| `rand.ulid` | `() => string` | ULID monotónico |

`rand.ulid()` usa un generador sincronizado global al proceso para mantenerse estrictamente monotónico en llamadas consecutivas.
