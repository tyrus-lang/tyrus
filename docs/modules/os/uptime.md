---
title: uptime
description: Read the system's uptime through the native tyrus:os module.
---

# uptime

`uptime` returns how many seconds have elapsed since the system itself last booted.

<!-- @include: ../../.fragments/modules/os/usage-uptime.md -->

## Signature

<SignatureBlock>uptime(): u64</SignatureBlock>

::: tip Not the current process's own uptime
This is the system's uptime, not the running program's. For how long the current process has been running, use [`process.uptime()`](../../docs/environment.md#process-information).
:::
