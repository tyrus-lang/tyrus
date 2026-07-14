---
title: Crypto
description: Primitivas criptográficas baseadas em crates Rust nativos.
---

# Crypto

Importe utilitários criptográficos de `rsts:crypto`.

## Digest

Funções de hashing one-shot que retornam `u8[]`.

`sha256(data: string): u8[]` computa um digest SHA-256. `sha384` e `sha512` também estão disponíveis. `md5` é apenas legado e não deve ser usado para fins de segurança.

## HMAC

`hmacSha256(data: string, key: u8[]): u8[]` computa um HMAC-SHA256. `hmacSha384` e `hmacSha512` também estão disponíveis.

## timingSafeEqual

`timingSafeEqual(a: u8[], b: u8[]): boolean` compara dois arrays de bytes em tempo constante para prevenir ataques de canal lateral. Retorna `false` se os tamanhos diferirem.

## encodeUtf8 / decodeUtf8

`encodeUtf8(s: string): u8[]` converte uma string para bytes UTF-8. `decodeUtf8(bytes: u8[]): string` converte bytes UTF-8 de volta para string.

<!-- @include: ../../../.fragments/modules/crypto/basic-usage.md -->

## Cipher

### `cipher.aes.encrypt`

`cipher.aes.encrypt(data: string, key: u8[]): u8[]` criptografa texto plano usando AES-256-GCM com um nonce aleatório de 12 bytes prepado ao ciphertext. A chave deve ter exatamente 32 bytes.

### `cipher.aes.decrypt`

`cipher.aes.decrypt(data: u8[], key: u8[]): string` descriptografa ciphertext AES-256-GCM, extraindo o nonce e verificando a tag de autenticação. Aborta com `ERR_CRYPTO_DECRYPTION_FAILED` em caso de incompatibilidade.

<!-- @include: ../../../.fragments/modules/crypto/cipher-usage.md -->

## Argon2

### `argon2.hash`

`argon2.hash(password: string): Promise<string>` faz hash de uma senha usando Argon2id com parâmetros recomendados pelo OWASP (m=65536, t=3, p=4). Retorna uma string com o hash codificado contendo o salt embutido.

### `argon2.verify`

`argon2.verify(hash: string, password: string): Promise<boolean>` verifica uma senha contra uma string de hash Argon2id.

Ambas as funções executam trabalho CPU-bound em um pool de threads bloqueantes via `tokio::task::spawn_blocking`.

## JWT

### `jwt.sign`

`jwt.sign(payload: string, secret: string): string` assina uma string de payload JSON com HMAC-SHA256 e retorna o token JWT compacto. Define automaticamente `exp` (24h) e `iat` se ausentes.

### `jwt.verify`

`jwt.verify(token: string, secret: string): string` verifica a assinatura de um token JWT e retorna os claims como string JSON. Retorna string vazia em caso de falha.

### `jwt.decode`

`jwt.decode(token: string): string` decodifica um JWT sem verificação de assinatura, retornando a string JSON dos claims.

<!-- @include: ../../../.fragments/modules/crypto/async-usage.md -->

## Random

### `rand.uuidv7`

`rand.uuidv7(): string` gera um UUIDv7 (RFC 9562), monotonico via counter sub-microsegundo.

### `rand.uuidv4`

`rand.uuidv4(): string` gera um UUIDv4 (RFC 4122) com 122 bits de entropia.

### `rand.ulid`

`rand.ulid(): string` gera um ULID, lexicograficamente ordenável com 48 bits de timestamp em milissegundos + 80 bits aleatórios.

### `rand.randomBytes`

`rand.randomBytes(length: u32): u8[]` gera bytes aleatórios criptograficamente seguros via `OsRng`.

### `rand.randomInt`

`rand.randomInt(min: i64, max: i64): i64` retorna um inteiro aleatório em `[min, max]`.

### `rand.randomFloat`

`rand.randomFloat(): f64` retorna um float aleatório em `[0.0, 1.0)`.
