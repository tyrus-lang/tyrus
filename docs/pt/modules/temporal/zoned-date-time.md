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

<!-- @include: ../../../.fragments/modules/temporal/zoned-date-time/api.md -->
