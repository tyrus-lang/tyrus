---
title: digest
description: Funções de hash criptográfico através de tyrus:crypto.
---

# digest

O namespace `digest` fornece hashing de uso único e incremental.

```tyrus
import { digest } from "tyrus:crypto";
import { utf8 } from "tyrus:encoding";

const data: u8[] = utf8.encode("hello world");
const hash: u8[] = digest.sha256(data);
```

## Funções

| Função | Assinatura |
|--------|-----------|
| `digest.sha256` | `(string \| u8[]) => u8[]` |
| `digest.sha384` | `(string \| u8[]) => u8[]` |
| `digest.sha512` | `(string \| u8[]) => u8[]` |
| `digest.md5` | `(string \| u8[]) => u8[]` |
| `digest.create` | `(string) => DigestStream` |

::: danger ATENÇÃO
`digest.md5` existe apenas para checksums de compatibilidade; MD5 possui colisões conhecidas e não deve proteger senhas, assinaturas, certificados ou integridade sensível à segurança.
:::

## DigestStream

`digest.create("sha256" | "sha384" | "sha512")` retorna um `DigestStream` para hashing incremental:

| Método | Assinatura | Descrição |
|--------|-----------|-----------|
| `update` | `(string \| u8[]) => DigestStream` | Alimenta dados, retorna self |
| `digest` | `() => u8[]` | Finaliza e retorna hash |
| `reset` | `() => DigestStream` | Reseta estado, retorna self |
| `dispose` | `() => void` | Liberação antecipada determinística |

O handle nativo é liberado automaticamente ao final do escopo léxico; `dispose()` permite liberação antecipada determinística e deve ser chamado no máximo uma vez. Algoritmos desconhecidos são rejeitados com `ERR_CRYPTO_DIGEST_ALGORITHM`.

```tyrus
import { digest } from "tyrus:crypto";
import { utf8 } from "tyrus:encoding";

const stream: DigestStream = digest.create("sha256");
stream.update(utf8.encode("hello "));
stream.update(utf8.encode("world"));
const hash: u8[] = stream.digest();
```
