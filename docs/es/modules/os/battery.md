---
title: battery
description: Lee información de batería mediante el módulo nativo tyrus:os.
---

# battery

`battery` devuelve la información de la primera batería como un `BatteryInfo?` nativo.

<!-- @include: ../../../.fragments/modules/os/usage-battery.md -->

## Firma

```tyrus
battery(): BatteryInfo?
```

::: tip La ausencia es un resultado válido
Los escritorios y la mayoría de los servidores no tienen batería alguna — eso es un resultado normal, no un fallo. Consulta [Interfaces y Enums](./types.md) para los campos de `BatteryInfo`.
:::
