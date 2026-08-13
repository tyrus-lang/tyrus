---
title: Duration
description: Unidades de calendario y reloj con signo.
---

# Duration

`Duration` almacena unidades de calendario y reloj con signo. Usa `durationTotal` solo con unidades de longitud fija; los años y meses requieren una referencia de calendario.

## API

- `durationFromFields(fields: Duration): Duration` valida y devuelve los campos de la duración.
- `durationTotal(value, unit): i64` convierte unidades de longitud fija, como segundos, minutos, horas y días.
- `plainDateAddDuration`, `plainDateSubtractDuration`, `plainTimeAddDuration`, `plainTimeSubtractDuration` y `zonedDateTimeAddDuration` aplican duraciones a valores temporales.
- `plainDateUntil`, `plainDateSince`, `plainTimeUntil`, `plainTimeSince` y `zonedDateTimeUntil` producen duraciones.
- `durationRound(value, unit, increment, mode, relativeTo)` redondea una duración; las unidades de calendario requieren la fecha explícita `relativeTo`.

```tyrus
import { Duration, PlainDate, durationFromFields, durationRound, durationTotal, plainDateAddDuration, plainDateFrom } from "tyrus:temporal";

const duration: Duration = durationFromFields({ years: 0, months: 0, weeks: 0, days: 0, hours: 1, minutes: 30, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 });
const minutes: i64 = durationTotal(duration, "minutes"); // 90
const date: PlainDate = plainDateFrom("2026-07-09");
const oneDay: Duration = durationFromFields({ years: 0, months: 0, weeks: 0, days: 1, hours: 0, minutes: 0, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 });
const result: PlainDate = plainDateAddDuration(date, oneDay); // 2026-07-10
const rounded: Duration = durationRound(duration, "minutes", 15, "halfExpand", date); // 1h 30m
```
