---
title: cpus
description: List logical CPU cores through the native tyrus:os module.
---

# cpus

`cpus` returns one `CpuInfo` per logical CPU core.

<!-- @include: ../../.fragments/modules/os/usage-cpus.md -->

## Signature

<SignatureBlock>cpus(): CpuInfo[]</SignatureBlock>

### CpuInfo Fields

| Field | Type | Meaning |
|-------|------|---------|
| `model` | `string` | The CPU model name (e.g. `"Intel(R) Core(TM) i5-10400F CPU @ 2.90GHz"`). |
| `speed` | `u32` | The core's frequency, in MHz. |
