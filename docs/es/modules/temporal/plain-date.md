---
title: PlainDate
description: Fechas de calendario sin hora ni zona horaria.
---

# PlainDate

`PlainDate` representa una fecha de calendario sin hora ni zona horaria. Sus operaciones son inmutables.

## API

- `plainDateFrom(value: string): Result<PlainDate, TemporalError>` analiza una fecha ISO.
- `plainDateFromFields(fields: PlainDate): PlainDate` valida los campos de la fecha.
- `plainDateToString(value: PlainDate): string` formatea la fecha como `YYYY-MM-DD`.
- `plainDateEquals(left, right): boolean` compara fechas por valor.
- `plainDateAddDays`, `plainDateAddMonths` y `plainDateAddYears` suman unidades de calendario con signo.
- `plainDateAddDuration` y `plainDateSubtractDuration` aplican una `Duration`.
- `plainDateWith(value, fields): PlainDate` devuelve una fecha con campos reemplazados.
- `plainDateUntil` y `plainDateSince` devuelven diferencias como `Duration`.
- `plainDateUntilWithOptions` y `plainDateSinceWithOptions` aceptan `largestUnit`, `smallestUnit`, `roundingIncrement` y `roundingMode`.
- `plainDateDayOfWeek` y `plainDateDayOfYear` devuelven consultas del calendario.

<!-- @include: ../../../.fragments/modules/temporal/plain-date/api.md -->
