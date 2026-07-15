---
title: Crypto
description: Native cryptographic primitives with explicit limits and authenticated encryption.
---

# Crypto

Import cryptographic utilities from `rsts:crypto`. Invalid input, authentication failure, resource-limit violations, and malformed cryptographic data are written to stderr and terminate the process with a non-zero status. Crypto errors are not catchable in the current API.

## Bytes and limits

`encodeUtf8(s: string): u8[]` converts text to UTF-8 bytes. `decodeUtf8(bytes: u8[]): string` rejects invalid UTF-8 with `ERR_CRYPTO_INVALID_UTF8`. General crypto inputs are limited to 64 MiB, and `rand.randomBytes` is limited to 16 MiB per call.

<!-- @include: ../../.fragments/modules/crypto/basic-usage.md -->

## Digest and HMAC

`digest.sha256`, `digest.sha384`, and `digest.sha512` accept `string | u8[]` and return raw digest bytes. `digest.md5` exists only for compatibility checksums; MD5 is collision-broken and must not protect passwords, signatures, certificates, or security-sensitive integrity.

`hmac.sha256`, `hmac.sha384`, and `hmac.sha512` accept `string | u8[]` for both data and key. Temporary key copies controlled by the runtime are zeroized after use.

`digest.create("sha256" | "sha384" | "sha512")` returns a `DigestStream`. Call `update(data)`, `digest()`, and `reset()` as needed. The native handle is released automatically at the end of its lexical scope; `dispose()` permits deterministic early release and must be called at most once. Unknown algorithms are rejected with `ERR_CRYPTO_DIGEST_ALGORITHM`.

## Constant-time comparison

`timingSafeEqual(a: string | u8[], b: string | u8[]): boolean` compares equal-length data in constant time. Different lengths return `false` immediately; the function does not conceal data length.

## Authenticated encryption

`cipher.aes.encrypt(data: string | u8[], key: u8[]): u8[]` creates a versioned AES-256-GCM envelope. `decryptText` authenticates before decoding UTF-8, while `decryptBytes` authenticates before returning bytes. The key must contain exactly 32 bytes.

`encryptWithAad`, `decryptTextWithAad`, and `decryptBytesWithAad` bind additional authenticated data to the envelope. Decryption must receive byte-for-byte identical AAD. The envelope authenticates its magic, version, algorithm identifier, nonce, ciphertext, tag, and supplied AAD.

<!-- @include: ../../.fragments/modules/crypto/cipher-usage.md -->

## Password hashing

`argon2.hash(password: string | u8[], options?): Promise<string>` uses Argon2id with a random 16-byte salt, a 32-byte output, and the default profile `m=65536`, `t=3`, `p=4`. Options may set `type: "argon2id"`, `memoryCost` from 19,456 to 262,144 KiB, `timeCost` from 2 to 10, `parallelism` from 1 to 16, and a non-empty binary `secret` up to 1,024 bytes. Text and binary passwords are limited to 1,024 bytes. `argon2.verify(hash, password: string | u8[], options?): Promise<boolean>` limits PHC strings to 4 KiB and validates untrusted parameters before allocating work. A peppered hash contains a non-secret authenticated marker; omitting `secret` when verifying it rejects with `ERR_CRYPTO_ARGON2_PEPPER_REQUIRED`, while a supplied but incorrect secret returns `false`. Store and rotate pepper separately from password hashes. `argon2.needsRehash(hash: string): boolean` validates the PHC string and reports whether its algorithm, version, parameters, salt length, or output length differs from the default profile.

At most four Argon2 operations run concurrently. Additional calls are rejected with `ERR_CRYPTO_ARGON2_BUSY` instead of building an unbounded CPU or memory queue.

## JWT

`jwt.sign(payloadJson: string, secret: string): string` and `jwt.verify(token, secret): string` support HS256 only. JWT payloads and tokens are limited to 1 MiB; secrets must contain 32 to 65,536 bytes. Signing adds `iat` when absent but never invents `exp`; applications that require expiration must include and validate an `exp` claim. Verification reports distinct codes for malformed tokens, invalid signatures, algorithms, claims, and expiration.

`jwt.decodeUnverified(token): string` parses claims without authenticating them. Its result is attacker-controlled and must never authorize access, establish identity, or make a security decision.

<!-- @include: ../../.fragments/modules/crypto/async-usage.md -->

## Secure random

`rand.randomBytes(length)`, `rand.randomInt(min, max)`, and `rand.randomFloat()` use cryptographically secure randomness. `randomInt` is inclusive and rejects `min > max`. `rand.uuidv4()` creates random UUIDs, `rand.uuidv7()` creates time-ordered UUIDs, and `rand.ulid()` uses a process-wide synchronized generator to remain strictly monotonic for consecutive calls.
