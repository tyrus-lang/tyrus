---
title: battery
description: Leia informações de bateria através do módulo nativo tyrus:os.
---

# battery

`battery` devolve as informações da primeira bateria como um `BatteryInfo?` nativo.

<!-- @include: ../../../.fragments/modules/os/usage-battery.md -->

## Assinatura

```tyrus
battery(): BatteryInfo?
```

::: tip Ausência é um resultado válido
Desktops e a maioria dos servidores não têm bateria nenhuma — isso é um resultado normal, não uma falha. Veja [Interfaces e Enums](./types.md) para os campos de `BatteryInfo`.
:::
