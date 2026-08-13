---
title: PlainDateTime
description: Datas de calendário combinadas com horários.
---

# PlainDateTime

`PlainDateTime` combina um `PlainDate` e um `PlainTime` sem fuso horário. A aritmética atravessa a meia-noite e preserva o calendário civil.

## API

- `plainDateTimeFrom(value: string): PlainDateTime` analisa texto de data e hora ISO.
- `plainDateTimeFromFields(fields: PlainDateTime): PlainDateTime` valida campos compostos.
- `plainDateTimeToString(value): string` formata texto ISO com `T`.
- `plainDateTimeEquals`, `plainDateTimeWith`, `plainDateTimeAddDuration` e `plainDateTimeSubtractDuration` fornecem operações imutáveis.
- `plainDateTimeUntil` e `plainDateTimeSince` retornam durações com sinal.
- `plainDateTimeUntilWithOptions` e `plainDateTimeSinceWithOptions` aceitam `largestUnit`, `smallestUnit`, `roundingIncrement` e `roundingMode`.

```tyrus
import { Duration, PlainDateTime, plainDateTimeAddDuration, plainDateTimeFrom, plainDateTimeToString, plainDateTimeUntil, plainDateTimeUntilWithOptions } from "tyrus:temporal";

const value: PlainDateTime = plainDateTimeFrom("2026-07-09T23:30:00");
const text: string = plainDateTimeToString(value); // "2026-07-09T23:30:00"
const duration: Duration = { years: 0, months: 0, weeks: 0, days: 0, hours: 1, minutes: 0, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 };
const next: PlainDateTime = plainDateTimeAddDuration(value, duration); // 2026-07-10T00:30:00
const difference: Duration = plainDateTimeUntil(value, next);
const rounded: Duration = plainDateTimeUntilWithOptions(value, next, "hours", "minutes", 30, "halfExpand"); // 1h 00m
```
