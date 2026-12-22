---
title: Tipo WebDate
description: Un momento en la zona horaria del visitante.
---

# WebDate

El momento que devuelve [`currentDate`](../text-utilities.md), en la zona horaria del visitante:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `year` | `i32` | Año, como `2026`. |
| `month` | `i32` | Mes, de `1` a `12`. |
| `day` | `i32` | Día del mes, desde `1`. |
| `weekday` | `i32` | Día de la semana, de `1` (lunes) a `7` (domingo). |
| `hour`, `minute`, `second` | `i32` | Hora del día, en 24 horas. |
| `isoDate` | `string` | La fecha como `AAAA-MM-DD`. |
| `epochMs` | `f64` | Milisegundos desde 1970, como los reciben `formatDate` y `formatDateTime`. |

<!-- @include: ../../../../.fragments/modules/web/types/webdate.md -->
