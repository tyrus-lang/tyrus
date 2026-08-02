---
title: battery
description: Read battery information through the native tyrus:os module.
---

# battery

`battery` returns the first battery's information as a native `BatteryInfo?`.

<!-- @include: ../../.fragments/modules/os/usage-battery.md -->

## Signature

```tyrus
battery(): BatteryInfo?
```

::: tip Absence is a valid outcome
Desktops and most servers have no battery at all — that is a normal result, not a failure. See [Interfaces and Enums](./types.md) for `BatteryInfo`'s fields.
:::
