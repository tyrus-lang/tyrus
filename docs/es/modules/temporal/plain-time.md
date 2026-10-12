---
title: PlainTime
description: Horas sin fecha ni zona horaria.
---

# PlainTime

`PlainTime` representa una hora sin fecha ni zona horaria. La suma atraviesa la medianoche y conserva la precisión de nanosegundos.

## API

- `plainTimeFrom(value: string): Result<PlainTime, TemporalError>` analiza un texto de reloj ISO.
- `plainTimeFromFields(fields: PlainTime): PlainTime` valida los campos de la hora.
- `plainTimeToString(value: PlainTime): string` formatea la hora.
- `plainTimeEquals(left, right): boolean` compara horas por valor.
- `plainTimeAddSeconds` y `plainTimeAddNanoseconds` suman unidades con signo y envuelven el reloj.
- `plainTimeAddDuration` y `plainTimeSubtractDuration` aplican una `Duration` de reloj.
- `plainTimeUntil` y `plainTimeSince` devuelven diferencias como `Duration`.
- `plainTimeUntilWithOptions` y `plainTimeSinceWithOptions` aceptan `largestUnit`, `smallestUnit`, `roundingIncrement` y `roundingMode`.
- `plainTimeSecondsUntil` y `plainTimeNanosecondsUntil` devuelven diferencias escalares.

<!-- @include: ../../../.fragments/modules/temporal/plain-time/api.md -->
