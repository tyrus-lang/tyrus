---
title: ZonedDateTime
description: Instantes absolutos asociados con zonas horarias IANA.
---

# ZonedDateTime

`ZonedDateTime` combina un instante absoluto con una zona horaria IANA versionada en el repositorio. El parsing exige el identificador IANA entre corchetes y lo conserva al formatear.

## API

- `zonedDateTimeFrom(value: string): ZonedDateTime` analiza una fecha y hora ISO con zona.
- `zonedDateTimeToInstant(value): Instant` elimina la proyección de calendario.
- `zonedDateTimeToString(value): string` formatea el valor con su zona.
- `zonedDateTimeEquals(left, right): boolean` compara los valores zonificados completos.
- `zonedDateTimeAddDuration(value, duration): ZonedDateTime` aplica una duración.
- `zonedDateTimeUntil(start, end): Duration` devuelve una diferencia con signo.
- `zonedDateTimeFormat(value, pattern): string` acepta `yyyy`, `MM`, `dd`, `HH`, `mm` y `ss`.

<!-- @include: ../../../.fragments/modules/temporal/zoned-date-time/api.md -->
