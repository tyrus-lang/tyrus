---
title: cpuTemp
description: Lee la temperatura de la CPU mediante el módulo nativo tyrus:os.
---

# cpuTemp

`cpuTemp` devuelve la mayor temperatura de sensor reportada — una aproximación de la temperatura del paquete de la CPU, ya que los sensores no se etiquetan de forma consistente como "CPU" entre plataformas.

<!-- @include: ../../../.fragments/modules/os/usage-cpu-temp.md -->

## Firma

```tyrus
cpuTemp(unit?: "celsius" | "fahrenheit"): f32?
```

`unit` es `"celsius"` por defecto cuando se omite. Pasar cualquier valor distinto de `"celsius"` o `"fahrenheit"` es un error de tipo en tiempo de compilación.

::: tip La ausencia es un resultado válido
Devuelve ausencia, no un programa abortado, cuando no hay ningún sensor térmico disponible — común en VMs, contenedores y plataformas sin backend de sensores.
:::
