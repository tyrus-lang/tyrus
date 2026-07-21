---
title: rand
description: Cryptographically secure random generation through tyrus:crypto.
---

# rand

The `rand` namespace provides cryptographically secure random value generation.

```tyrus
import { rand } from "tyrus:crypto";

const bytes: u8[] = rand.randomBytes(32);
const num: i64 = rand.randomInt(1, 100);
const id: string = rand.uuidv7();
```

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `rand.randomBytes` | `(u32) => u8[]` | CSPRNG bytes (limited to 16 MiB per call) |
| `rand.randomInt` | `(i64, i64) => i64` | Random integer, inclusive, rejects `min > max` |
| `rand.randomFloat` | `() => f64` | Random float in `[0, 1)` |
| `rand.uuidv4` | `() => string` | Random UUID |
| `rand.uuidv7` | `() => string` | Time-ordered UUID |
| `rand.ulid` | `() => string` | Monotonic ULID |

`rand.ulid()` uses a process-wide synchronized generator to remain strictly monotonic for consecutive calls.
