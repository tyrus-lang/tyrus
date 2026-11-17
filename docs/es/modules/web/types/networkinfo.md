---
title: Tipo NetworkInfo
description: Tipo de conexión efectivo, ancho de banda, latencia y ahorro de datos.
---

# NetworkInfo

Representa la telemetría de conectividad y red devuelta por `getNetworkInfo`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `effectiveType` | `string` | Tipo de red efectivo (ej. `"4g"`, `"3g"`). |
| `downlink` | `f64` | Ancho de banda de descarga estimado en megabits por segundo. |
| `rtt` | `i32` | Tiempo de latencia de ida y vuelta estimado en milisegundos. |
| `saveData` | `boolean` | Verdadero si el usuario activó el modo de ahorro de datos. |



<!-- @include: ../../../../.fragments/modules/web/types/networkinfo.md -->
