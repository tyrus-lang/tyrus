---
title: Tipo WebDate
description: Um momento no fuso horário do visitante.
---

# WebDate

O momento retornado por [`currentDate`](../text-utilities.md), no fuso horário do visitante:

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `year` | `i32` | Ano, como `2026`. |
| `month` | `i32` | Mês, de `1` a `12`. |
| `day` | `i32` | Dia do mês, a partir de `1`. |
| `weekday` | `i32` | Dia da semana, de `1` (segunda) a `7` (domingo). |
| `hour`, `minute`, `second` | `i32` | Hora do dia, em 24 horas. |
| `isoDate` | `string` | A data como `AAAA-MM-DD`. |
| `epochMs` | `f64` | Milissegundos desde 1970, como `formatDate` e `formatDateTime` recebem. |

<!-- @include: ../../../../.fragments/modules/web/types/webdate.md -->
