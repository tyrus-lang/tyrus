---
title: argon2
description: Argon2id password hashing through tyrus:crypto.
---

# argon2

The `argon2` namespace provides Argon2id password hashing with configurable parameters.

<!-- @include: ../../.fragments/modules/crypto/async-usage.md -->

## Functions

| Function | Signature |
|----------|-----------|
| `argon2.hash` | `(string \| u8[], options?) => Promise<string>` |
| `argon2.verify` | `(string, string \| u8[], options?) => Promise<boolean>` |
| `argon2.needsRehash` | `(string) => boolean` |

`argon2.hash` uses Argon2id with a random 16-byte salt, a 32-byte output, and the default profile `m=65536`, `t=3`, `p=4`. Options may set `type: "argon2id"`, `memoryCost` from 19,456 to 262,144 KiB, `timeCost` from 2 to 10, `parallelism` from 1 to 16, and a non-empty binary `secret` up to 1,024 bytes. Text and binary passwords are limited to 1,024 bytes.

`argon2.verify` limits PHC strings to 4 KiB and validates untrusted parameters before allocating work. A peppered hash contains a non-secret authenticated marker; omitting `secret` when verifying it rejects with `ERR_CRYPTO_ARGON2_PEPPER_REQUIRED`, while a supplied but incorrect secret returns `false`. Store and rotate pepper separately from password hashes.

`argon2.needsRehash` validates the PHC string and reports whether its algorithm, version, parameters, salt length, or output length differs from the default profile.

::: warning Concurrency limit
At most four Argon2 operations run concurrently. Additional calls are rejected with `ERR_CRYPTO_ARGON2_BUSY`.
:::
