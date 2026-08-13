---
title: PlainTime
description: Horários sem data ou fuso horário.
---

# PlainTime

`PlainTime` representa um horário sem data ou fuso horário. A adição atravessa a meia-noite e preserva a precisão de nanossegundos.

## API

- `plainTimeFrom(value: string): PlainTime` analisa um texto de relógio ISO.
- `plainTimeFromFields(fields: PlainTime): PlainTime` valida os campos do horário.
- `plainTimeToString(value: PlainTime): string` formata o horário.
- `plainTimeEquals(left, right): boolean` compara horários por valor.
- `plainTimeAddSeconds` e `plainTimeAddNanoseconds` adicionam unidades com sinal e fazem o horário circular.
- `plainTimeAddDuration` e `plainTimeSubtractDuration` aplicam uma `Duration` de relógio.
- `plainTimeUntil` e `plainTimeSince` retornam diferenças em `Duration`.
- `plainTimeUntilWithOptions` e `plainTimeSinceWithOptions` aceitam `largestUnit`, `smallestUnit`, `roundingIncrement` e `roundingMode`.
- `plainTimeSecondsUntil` e `plainTimeNanosecondsUntil` retornam diferenças escalares.

```tyrus
import { Duration, PlainTime, plainTimeAddNanoseconds, plainTimeFrom, plainTimeNanosecondsUntil, plainTimeSince, plainTimeSubtractDuration, plainTimeToString, plainTimeUntil, plainTimeUntilWithOptions } from "tyrus:temporal";

const time: PlainTime = plainTimeFrom("14:30:15.500");
const text: string = plainTimeToString(time); // "14:30:15.5"
const shiftedTime: PlainTime = plainTimeAddNanoseconds(time, 750_000_000);
const nanoseconds: i64 = plainTimeNanosecondsUntil(time, shiftedTime); // 750000000
const duration: Duration = { years: 0, months: 0, weeks: 0, days: 0, hours: 1, minutes: 0, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 };
const later: PlainTime = plainTimeSubtractDuration(shiftedTime, duration);
const difference: Duration = plainTimeUntil(time, shiftedTime);
const elapsed: Duration = plainTimeSince(shiftedTime, time);
const rounded: Duration = plainTimeUntilWithOptions(time, shiftedTime, "hours", "minutes", 15, "halfExpand"); // 0h 45m
```
