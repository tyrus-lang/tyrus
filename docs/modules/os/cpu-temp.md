---
title: cpuTemp
description: Read the CPU temperature through the native tyrus:os module.
---

# cpuTemp

`cpuTemp` returns the highest reported sensor temperature — an approximation of the CPU package temperature, since sensors are not labeled consistently as "CPU" across platforms.

<!-- @include: ../../.fragments/modules/os/usage-cpu-temp.md -->

## Signature

```tyrus
cpuTemp(unit?: "celsius" | "fahrenheit"): f32?
```

`unit` defaults to `"celsius"` when omitted. Passing any value other than `"celsius"` or `"fahrenheit"` is a compile-time type error.

::: tip Absence is a valid outcome
Returns absent, not an aborted program, when no thermal sensor is available — common in VMs, containers, and on platforms without a sensor backend.
:::
