---
title: cpuTemp
description: Leia a temperatura da CPU através do módulo nativo tyrus:os.
---

# cpuTemp

`cpuTemp` devolve a maior temperatura de sensor reportada — uma aproximação da temperatura do pacote da CPU, já que os sensores não são rotulados de forma consistente como "CPU" entre plataformas.

<!-- @include: ../../../.fragments/modules/os/usage-cpu-temp.md -->

## Assinatura

```tyrus
cpuTemp(unit?: "celsius" | "fahrenheit"): f32?
```

`unit` assume `"celsius"` por padrão quando omitido. Passar qualquer valor diferente de `"celsius"` ou `"fahrenheit"` é um erro de tipo em tempo de compilação.

::: tip Ausência é um resultado válido
Devolve ausência, não um programa abortado, quando nenhum sensor térmico está disponível — comum em VMs, containers e plataformas sem backend de sensores.
:::
