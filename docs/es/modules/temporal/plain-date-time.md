---
title: PlainDateTime
description: Fechas de calendario combinadas con horas.
---

# PlainDateTime

`PlainDateTime` combina un `PlainDate` y un `PlainTime` sin zona horaria. La aritmética atraviesa la medianoche y conserva el calendario civil.

## API

- `plainDateTimeFrom(value: string): Result<PlainDateTime, TemporalError>` analiza texto de fecha y hora ISO.
- `plainDateTimeFromFields(fields: PlainDateTime): PlainDateTime` valida campos compuestos.
- `plainDateTimeToString(value): string` formatea texto ISO con `T`.
- `plainDateTimeEquals`, `plainDateTimeWith`, `plainDateTimeAddDuration` y `plainDateTimeSubtractDuration` proporcionan operaciones inmutables.
- `plainDateTimeUntil` y `plainDateTimeSince` devuelven duraciones con signo.
- `plainDateTimeUntilWithOptions` y `plainDateTimeSinceWithOptions` aceptan `largestUnit`, `smallestUnit`, `roundingIncrement` y `roundingMode`.

<!-- @include: ../../../.fragments/modules/temporal/plain-date-time/api.md -->
