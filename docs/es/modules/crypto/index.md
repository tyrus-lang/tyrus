---
title: Crypto
description: Primitivas criptográficas respaldadas por crates Rust nativos.
---

# Crypto

Importa utilidades criptográficas desde `rsts:crypto`.

## Digest

Funciones de hashing one-shot que retornan `u8[]`.

`sha256(data: string): u8[]` computa un digest SHA-256. `sha384` y `sha512` también están disponibles. `md5` es solo legacy y no debe usarse para propósitos de seguridad.

## HMAC

`hmacSha256(data: string, key: u8[]): u8[]` computa un HMAC-SHA256. `hmacSha384` y `hmacSha512` también están disponibles.

## timingSafeEqual

`timingSafeEqual(a: u8[], b: u8[]): boolean` compara dos arrays de bytes en tiempo constante para prevenir ataques de canal lateral. Retorna `false` si las longitudes difieren.

## encodeUtf8 / decodeUtf8

`encodeUtf8(s: string): u8[]` convierte un string a bytes UTF-8. `decodeUtf8(bytes: u8[]): string` convierte bytes UTF-8 de vuelta a string.

<!-- @include: ../../../.fragments/modules/crypto/basic-usage.md -->

## Cipher

### `cipher.aes.encrypt`

`cipher.aes.encrypt(data: string, key: u8[]): u8[]` cifra texto plano usando AES-256-GCM con un nonce aleatorio de 12 bytes antepuesto al ciphertext. La clave debe tener exactamente 32 bytes.

### `cipher.aes.decrypt`

`cipher.aes.decrypt(data: u8[], key: u8[]): string` descifra ciphertext AES-256-GCM, extrayendo el nonce y verificando la tag de autenticación. Aborta con `ERR_CRYPTO_DECRYPTION_FAILED` en caso de incompatible.

<!-- @include: ../../../.fragments/modules/crypto/cipher-usage.md -->

## Argon2

### `argon2.hash`

`argon2.hash(password: string): Promise<string>` hashea una contraseña usando Argon2id con parámetros recomendados por OWASP (m=65536, t=3, p=4). Retorna un string con el hash codificado contendo el salt embebido.

### `argon2.verify`

`argon2.verify(hash: string, password: string): Promise<boolean>` verifica una contraseña contra un string de hash Argon2id.

Ambas funciones ejecutan trabajo CPU-bound en un pool de threads bloqueantes via `tokio::task::spawn_blocking`.

## JWT

### `jwt.sign`

`jwt.sign(payload: string, secret: string): string` firma un string de payload JSON con HMAC-SHA256 y retorna el token JWT compacto. Establece automáticamente `exp` (24h) e `iat` si están ausentes.

### `jwt.verify`

`jwt.verify(token: string, secret: string): string` verifica la firma de un token JWT y retorna los claims como string JSON. Retorna string vacío en caso de fallo.

### `jwt.decode`

`jwt.decode(token: string): string` decodifica un JWT sin verificación de firma, retornando la string JSON de los claims.

<!-- @include: ../../../.fragments/modules/crypto/async-usage.md -->

## Random

### `rand.uuidv7`

`rand.uuidv7(): string` genera un UUIDv7 (RFC 9562), monótono via counter sub-microsegundo.

### `rand.uuidv4`

`rand.uuidv4(): string` genera un UUIDv4 (RFC 4122) con 122 bits de entropía.

### `rand.ulid`

`rand.ulid(): string` genera un ULID, lexicográficamente ordenable con 48 bits de timestamp en milisegundos + 80 bits aleatorios.

### `rand.randomBytes`

`rand.randomBytes(length: u32): u8[]` genera bytes aleatorios criptográficamente seguros via `OsRng`.

### `rand.randomInt`

`rand.randomInt(min: i64, max: i64): i64` retorna un entero aleatorio en `[min, max]`.

### `rand.randomFloat`

`rand.randomFloat(): f64` retorna un float aleatorio en `[0.0, 1.0)`.
