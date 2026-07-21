---
title: argon2
description: Hashing de senhas Argon2id através de tyrus:crypto.
---

# argon2

O namespace `argon2` fornece hashing de senhas Argon2id com parâmetros configuráveis.

<!-- @include: ../../../.fragments/modules/crypto/async-usage.md -->

## Funções

| Função | Assinatura |
|--------|-----------|
| `argon2.hash` | `(string \| u8[], options?) => Promise<string>` |
| `argon2.verify` | `(string, string \| u8[], options?) => Promise<boolean>` |
| `argon2.needsRehash` | `(string) => boolean` |

`argon2.hash` usa Argon2id com salt aleatório de 16 bytes, saída de 32 bytes e o perfil padrão `m=65536`, `t=3`, `p=4`. As opções podem definir `type: "argon2id"`, `memoryCost` de 19.456 a 262.144 KiB, `timeCost` de 2 a 10, `parallelism` de 1 a 16 e um `secret` binário não vazio de até 1.024 bytes. Senhas textuais e binárias são limitadas a 1.024 bytes.

`argon2.verify` limita strings PHC a 4 KiB e valida parâmetros não confiáveis antes de alocar trabalho. Um hash com pepper contém um marcador autenticado não secreto; omitir `secret` ao verificá-lo rejeita com `ERR_CRYPTO_ARGON2_PEPPER_REQUIRED`, enquanto fornecer um secret incorreto retorna `false`. Armazene e rotacione o pepper separadamente dos hashes de senha.

`argon2.needsRehash` valida a string PHC e informa se algoritmo, versão, parâmetros, tamanho do salt ou tamanho da saída diferem do perfil padrão.

::: warning Limite de concorrência
No máximo quatro operações Argon2 executam simultaneamente. Chamadas adicionais são rejeitadas com `ERR_CRYPTO_ARGON2_BUSY`.
:::
