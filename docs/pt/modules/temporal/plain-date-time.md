---
title: PlainDateTime
description: Datas de calendário combinadas com horários.
---

# PlainDateTime

`PlainDateTime` combina um `PlainDate` e um `PlainTime` sem fuso horário. A aritmética atravessa a meia-noite e preserva o calendário civil.

## API

- `plainDateTimeFrom(value: string): Result<PlainDateTime, TemporalError>` analisa texto de data e hora ISO.
- `plainDateTimeFromFields(fields: PlainDateTime): PlainDateTime` valida campos compostos.
- `plainDateTimeToString(value): string` formata texto ISO com `T`.
- `plainDateTimeEquals`, `plainDateTimeWith`, `plainDateTimeAddDuration` e `plainDateTimeSubtractDuration` fornecem operações imutáveis.
- `plainDateTimeUntil` e `plainDateTimeSince` retornam durações com sinal.
- `plainDateTimeUntilWithOptions` e `plainDateTimeSinceWithOptions` aceitam `largestUnit`, `smallestUnit`, `roundingIncrement` e `roundingMode`.

<!-- @include: ../../../.fragments/modules/temporal/plain-date-time/api.md -->
