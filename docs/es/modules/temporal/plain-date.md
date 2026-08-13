---
title: PlainDate
description: Fechas de calendario sin hora ni zona horaria.
---

# PlainDate

`PlainDate` representa una fecha de calendario sin hora ni zona horaria. Sus operaciones son inmutables.

## API

- `plainDateFrom(value: string): PlainDate` analiza una fecha ISO.
- `plainDateFromFields(fields: PlainDate): PlainDate` valida los campos de la fecha.
- `plainDateToString(value: PlainDate): string` formatea la fecha como `YYYY-MM-DD`.
- `plainDateEquals(left, right): boolean` compara fechas por valor.
- `plainDateAddDays`, `plainDateAddMonths` y `plainDateAddYears` suman unidades de calendario con signo.
- `plainDateAddDuration` y `plainDateSubtractDuration` aplican una `Duration`.
- `plainDateWith(value, fields): PlainDate` devuelve una fecha con campos reemplazados.
- `plainDateUntil` y `plainDateSince` devuelven diferencias como `Duration`.
- `plainDateUntilWithOptions` y `plainDateSinceWithOptions` aceptan `largestUnit`, `smallestUnit`, `roundingIncrement` y `roundingMode`.
- `plainDateDayOfWeek` y `plainDateDayOfYear` devuelven consultas del calendario.

```tyrus
import { Duration, PlainDate, plainDateAddDays, plainDateFrom, plainDateSince, plainDateSubtractDuration, plainDateToString, plainDateUntil, plainDateUntilWithOptions, plainDateWith } from "tyrus:temporal";

const date: PlainDate = plainDateFrom("2026-07-09");
const text: string = plainDateToString(date); // "2026-07-09"
const next: PlainDate = plainDateAddDays(date, 1);
const holiday: PlainDate = plainDateWith(date, { year: 2026, month: 12, day: 25 });
const duration: Duration = { years: 0, months: 0, weeks: 0, days: 1, hours: 0, minutes: 0, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 };
const difference: Duration = plainDateUntil(date, next);
const elapsed: Duration = plainDateSince(next, date);
const previous: PlainDate = plainDateSubtractDuration(date, duration);
const rounded: Duration = plainDateUntilWithOptions(date, next, "days", "days", 1, "trunc"); // 1 day
```
