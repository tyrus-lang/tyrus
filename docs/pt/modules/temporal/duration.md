---
title: Duration
description: Unidades de calendário e relógio com sinal.
---

# Duration

`Duration` armazena unidades de calendário e relógio com sinal. Use `durationTotal` apenas com unidades de tamanho fixo; anos e meses exigem uma referência de calendário.

## API

- `durationFromFields(fields: Duration): Duration` valida e retorna os campos da duração.
- `durationTotal(value, unit): i64` converte unidades de tamanho fixo, como segundos, minutos, horas e dias.
- `plainDateAddDuration`, `plainDateSubtractDuration`, `plainTimeAddDuration`, `plainTimeSubtractDuration` e `zonedDateTimeAddDuration` aplicam durações a valores temporais.
- `plainDateUntil`, `plainDateSince`, `plainTimeUntil`, `plainTimeSince` e `zonedDateTimeUntil` produzem durações.
- `durationRound(value, unit, increment, mode, relativeTo)` arredonda uma duração; unidades de calendário exigem a data explícita `relativeTo`.

```tyrus
import { Duration, PlainDate, durationFromFields, durationRound, durationTotal, plainDateAddDuration, plainDateFrom } from "tyrus:temporal";

const duration: Duration = durationFromFields({ years: 0, months: 0, weeks: 0, days: 0, hours: 1, minutes: 30, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 });
const minutes: i64 = durationTotal(duration, "minutes"); // 90
const date: PlainDate = plainDateFrom("2026-07-09");
const oneDay: Duration = durationFromFields({ years: 0, months: 0, weeks: 0, days: 1, hours: 0, minutes: 0, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 });
const result: PlainDate = plainDateAddDuration(date, oneDay); // 2026-07-10
const rounded: Duration = durationRound(duration, "minutes", 15, "halfExpand", date); // 1h 30m
```
