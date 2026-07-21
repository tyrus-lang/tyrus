---
title: cipher
description: Criptografia autenticada AES-256-GCM através de tyrus:crypto.
---

# cipher

O namespace `cipher.aes` fornece criptografia e descriptografia autenticada AES-256-GCM.

<!-- @include: ../../../.fragments/modules/crypto/cipher-usage.md -->

## Funções

| Função | Assinatura |
|--------|-----------|
| `cipher.aes.encrypt` | `(string \| u8[], u8[]) => u8[]` |
| `cipher.aes.encryptWithAad` | `(string \| u8[], u8[], u8[]) => u8[]` |
| `cipher.aes.decryptText` | `(u8[], u8[]) => string` |
| `cipher.aes.decryptBytes` | `(u8[], u8[]) => u8[]` |
| `cipher.aes.decryptTextWithAad` | `(u8[], u8[], u8[]) => string` |
| `cipher.aes.decryptBytesWithAad` | `(u8[], u8[], u8[]) => u8[]` |

`encrypt` cria um envelope AES-256-GCM versionado. `decryptText` autentica antes de decodificar UTF-8, enquanto `decryptBytes` autentica antes de retornar bytes. A chave deve conter exatamente 32 bytes.

`encryptWithAad`, `decryptTextWithAad` e `decryptBytesWithAad` vinculam dados autenticados adicionais ao envelope. A descriptografia deve receber AAD idêntico byte a byte. O envelope autentica magic, versão, identificador do algoritmo, nonce, ciphertext, tag e o AAD fornecido.
