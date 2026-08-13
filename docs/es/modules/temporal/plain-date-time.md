---
title: PlainDateTime
description: Fechas de calendario combinadas con horas.
---

# PlainDateTime

`PlainDateTime` combina un `PlainDate` y un `PlainTime` sin zona horaria. La aritmética atraviesa la medianoche y conserva el calendario civil.

## API

- `plainDateTimeFrom(value: string): PlainDateTime` analiza texto de fecha y hora ISO.
- `plainDateTimeFromFields(fields: PlainDateTime): PlainDateTime` valida campos compuestos.
- `plainDateTimeToString(value): string` formatea texto ISO con `T`.
- `plainDateTimeEquals`, `plainDateTimeWith`, `plainDateTimeAddDuration` y `plainDateTimeSubtractDuration` proporcionan operaciones inmutables.
- `plainDateTimeUntil` y `plainDateTimeSince` devuelven duraciones con signo.
- `plainDateTimeUntilWithOptions` y `plainDateTimeSinceWithOptions` aceptan `largestUnit`, `smallestUnit`, `roundingIncrement` y `roundingMode`.

```tyrus
import { Duration, PlainDateTime, plainDateTimeAddDuration, plainDateTimeFrom, plainDateTimeToString, plainDateTimeUntil, plainDateTimeUntilWithOptions } from "tyrus:temporal";

const value: PlainDateTime = plainDateTimeFrom("2026-07-09T23:30:00");
const text: string = plainDateTimeToString(value); // "2026-07-09T23:30:00"
const duration: Duration = { years: 0, months: 0, weeks: 0, days: 0, hours: 1, minutes: 0, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 };
const next: PlainDateTime = plainDateTimeAddDuration(value, duration); // 2026-07-10T00:30:00
const difference: Duration = plainDateTimeUntil(value, next);
const rounded: Duration = plainDateTimeUntilWithOptions(value, next, "hours", "minutes", 30, "halfExpand"); // 1h 00m
```
