---
title: PlainTime
description: Horários sem data ou fuso horário.
---

# PlainTime

`PlainTime` representa um horário sem data ou fuso horário. A adição atravessa a meia-noite e preserva a precisão de nanossegundos.

## API

- `plainTimeFrom(value: string): Result<PlainTime, TemporalError>` analisa um texto de relógio ISO.
- `plainTimeFromFields(fields: PlainTime): PlainTime` valida os campos do horário.
- `plainTimeToString(value: PlainTime): string` formata o horário.
- `plainTimeEquals(left, right): boolean` compara horários por valor.
- `plainTimeAddSeconds` e `plainTimeAddNanoseconds` adicionam unidades com sinal e fazem o horário circular.
- `plainTimeAddDuration` e `plainTimeSubtractDuration` aplicam uma `Duration` de relógio.
- `plainTimeUntil` e `plainTimeSince` retornam diferenças em `Duration`.
- `plainTimeUntilWithOptions` e `plainTimeSinceWithOptions` aceitam `largestUnit`, `smallestUnit`, `roundingIncrement` e `roundingMode`.
- `plainTimeSecondsUntil` e `plainTimeNanosecondsUntil` retornam diferenças escalares.

<!-- @include: ../../../.fragments/modules/temporal/plain-time/api.md -->
