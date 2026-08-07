---
title: PlainTime
description: Horas sin fecha ni zona horaria.
---

# PlainTime

`PlainTime` representa una hora sin fecha ni zona horaria. La suma atraviesa la medianoche y conserva la precisión de nanosegundos.

## API

- `plainTimeFrom(value: string): PlainTime` analiza un texto de reloj ISO.
- `plainTimeFromFields(fields: PlainTime): PlainTime` valida los campos de la hora.
- `plainTimeToString(value: PlainTime): string` formatea la hora.
- `plainTimeEquals(left, right): boolean` compara horas por valor.
- `plainTimeAddSeconds` y `plainTimeAddNanoseconds` suman unidades con signo y envuelven el reloj.
- `plainTimeAddDuration` y `plainTimeSubtractDuration` aplican una `Duration` de reloj.
- `plainTimeUntil` y `plainTimeSince` devuelven diferencias como `Duration`.
- `plainTimeUntilWithOptions` y `plainTimeSinceWithOptions` aceptan `largestUnit`, `smallestUnit`, `roundingIncrement` y `roundingMode`.
- `plainTimeSecondsUntil` y `plainTimeNanosecondsUntil` devuelven diferencias escalares.

```tyrus
import { Duration, PlainTime, plainTimeAddNanoseconds, plainTimeFrom, plainTimeNanosecondsUntil, plainTimeSince, plainTimeSubtractDuration, plainTimeToString, plainTimeUntil, plainTimeUntilWithOptions } from "tyrus:temporal";

const time: PlainTime = plainTimeFrom("14:30:15.500");
const text: string = plainTimeToString(time); // "14:30:15.5"
const precise: PlainTime = plainTimeAddNanoseconds(time, 750_000_000);
const nanoseconds: i64 = plainTimeNanosecondsUntil(time, precise); // 750000000
const duration: Duration = { years: 0, months: 0, weeks: 0, days: 0, hours: 1, minutes: 0, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 };
const later: PlainTime = plainTimeSubtractDuration(precise, duration);
const difference: Duration = plainTimeUntil(time, precise);
const elapsed: Duration = plainTimeSince(precise, time);
const rounded: Duration = plainTimeUntilWithOptions(time, precise, "hours", "minutes", 15, "halfExpand"); // 0h 45m
```
