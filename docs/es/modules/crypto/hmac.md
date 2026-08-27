---
title: hmac
description: Autenticación por hash con clave a través de tyrus:crypto.
---

# hmac

El namespace `hmac` proporciona funciones HMAC para mensajes autenticados.

```tyrus
import { hmac } from "tyrus:crypto";
import { utf8 } from "tyrus:encoding";

const data: u8[] = utf8.encode("message");
const key: u8[] = utf8.encode("secret-key");
const mac: u8[] = hmac.sha256(data, key);
```

## Funciones

| Función | Firma |
|---------|-------|
| `hmac.sha256` | `(string \| u8[], string \| u8[]) => u8[]` |
| `hmac.sha384` | `(string \| u8[], string \| u8[]) => u8[]` |
| `hmac.sha512` | `(string \| u8[], string \| u8[]) => u8[]` |

Tanto `data` como `key` aceptan `string | u8[]`. Las copias temporales de claves controladas por el runtime se ponen a cero después de usarlas.

Use `timingSafeEqual` para verificar HMACs en tiempo constante.
