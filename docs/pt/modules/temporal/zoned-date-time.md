---
title: ZonedDateTime
description: Instantes absolutos associados a fusos horários IANA.
---

# ZonedDateTime

`ZonedDateTime` combina um instante absoluto com um fuso horário IANA versionado no repositório. O parsing exige o identificador IANA entre colchetes e o preserva ao formatar.

## API

- `zonedDateTimeFrom(value: string): ZonedDateTime` analisa uma data e hora ISO com fuso.
- `zonedDateTimeToInstant(value): Instant` remove a projeção de calendário.
- `zonedDateTimeToString(value): string` formata o valor com seu fuso.
- `zonedDateTimeEquals(left, right): boolean` compara os valores zonados completos.
- `zonedDateTimeAddDuration(value, duration): ZonedDateTime` aplica uma duração.
- `zonedDateTimeUntil(start, end): Duration` retorna uma diferença com sinal.
- `zonedDateTimeFormat(value, pattern): string` aceita `yyyy`, `MM`, `dd`, `HH`, `mm` e `ss`.

```tyrus
import { Duration, Instant, ZonedDateTime, zonedDateTimeAddDuration, zonedDateTimeEquals, zonedDateTimeFormat, zonedDateTimeFrom, zonedDateTimeToInstant, zonedDateTimeToString, zonedDateTimeUntil } from "tyrus:temporal";

const meeting: ZonedDateTime = zonedDateTimeFrom("2026-07-09T14:30:00-03:00[America/Sao_Paulo]");
const instant: Instant = zonedDateTimeToInstant(meeting);
const text: string = zonedDateTimeToString(meeting); // "2026-07-09T14:30:00-03:00[America/Sao_Paulo]"
const duration: Duration = { years: 0, months: 0, weeks: 0, days: 0, hours: 1, minutes: 0, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 };
const later: ZonedDateTime = zonedDateTimeAddDuration(meeting, duration);
const same: boolean = zonedDateTimeEquals(meeting, meeting); // true
const difference: Duration = zonedDateTimeUntil(meeting, later);
const formatted: string = zonedDateTimeFormat(later, "yyyy-MM-dd HH:mm"); // "2026-07-09 15:30"
```
