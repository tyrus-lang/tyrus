---
title: Crypto
description: Cryptographic primitives backed by native Rust crates.
---

# Crypto

Import cryptographic utilities from `rsts:crypto`.

## Digest

One-shot hashing functions returning `u8[]`.

`sha256(data: string): u8[]` computes a SHA-256 digest. `sha384` and `sha512` are also available. `md5` is legacy-only and must not be used for security purposes.

## HMAC

`hmacSha256(data: string, key: u8[]): u8[]` computes an HMAC-SHA256. `hmacSha384` and `hmacSha512` are also available.

## timingSafeEqual

`timingSafeEqual(a: u8[], b: u8[]): boolean` compares two byte arrays in constant time to prevent timing attacks. Returns `false` if lengths differ.

## encodeUtf8 / decodeUtf8

`encodeUtf8(s: string): u8[]` converts a string to UTF-8 bytes. `decodeUtf8(bytes: u8[]): string` converts UTF-8 bytes back to a string.

<!-- @include: ../../.fragments/modules/crypto/basic-usage.md -->

## Cipher

### `cipher.aes.encrypt`

`cipher.aes.encrypt(data: string, key: u8[]): u8[]` encrypts plaintext using AES-256-GCM with a random 12-byte nonce prepended to the ciphertext. The key must be exactly 32 bytes.

### `cipher.aes.decrypt`

`cipher.aes.decrypt(data: u8[], key: u8[]): string` decrypts AES-256-GCM ciphertext, extracting the nonce and verifying the authentication tag. Aborts with `ERR_CRYPTO_DECRYPTION_FAILED` on mismatch.

<!-- @include: ../../.fragments/modules/crypto/cipher-usage.md -->

## Argon2

### `argon2.hash`

`argon2.hash(password: string): Promise<string>` hashes a password using Argon2id with OWASP-recommended parameters (m=65536, t=3, p=4). Returns a string containing the encoded hash with embedded salt.

### `argon2.verify`

`argon2.verify(hash: string, password: string): Promise<boolean>` verifies a password against an Argon2id hash string.

Both functions run CPU-bound work on a blocking thread pool via `tokio::task::spawn_blocking`.

## JWT

### `jwt.sign`

`jwt.sign(payload: string, secret: string): string` signs a JSON payload string with HMAC-SHA256 and returns the compact JWT token. Automatically sets `exp` (24h) and `iat` if absent.

### `jwt.verify`

`jwt.verify(token: string, secret: string): string` verifies a JWT token signature and returns the claims as a JSON string. Returns an empty string on failure.

### `jwt.decode`

`jwt.decode(token: string): string` decodes a JWT without signature verification, returning the claims JSON string.

<!-- @include: ../../.fragments/modules/crypto/async-usage.md -->

## Random

### `rand.uuidv7`

`rand.uuidv7(): string` generates a UUIDv7 (RFC 9562), monotonic via sub-microsecond counter.

### `rand.uuidv4`

`rand.uuidv4(): string` generates a UUIDv4 (RFC 4122) with 122 bits of entropy.

### `rand.ulid`

`rand.ulid(): string` generates a ULID, lexicographically sortable with 48-bit millisecond timestamp + 80 random bits.

### `rand.randomBytes`

`rand.randomBytes(length: u32): u8[]` generates cryptographically secure random bytes via `OsRng`.

### `rand.randomInt`

`rand.randomInt(min: i64, max: i64): i64` returns a random integer in `[min, max]`.

### `rand.randomFloat`

`rand.randomFloat(): f64` returns a random float in `[0.0, 1.0)`.
