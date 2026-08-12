---
title: loadAvg
description: Read the system load averages through the native tyrus:os module.
---

# loadAvg

`loadAvg` returns the 1/5/15-minute load averages as `[one, five, fifteen]`.

<!-- @include: ../../.fragments/modules/os/usage-load-avg.md -->

## Signature

<SignatureBlock>loadAvg(): f64[]</SignatureBlock>

::: tip Always exactly 3 values
On Windows, which has no concept of a load average, all three are `0.0`.
:::
