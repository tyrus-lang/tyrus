---
title: Instant
description: Puntos absolutos en la línea temporal de tyrus.
---

# Instant

`Instant` representa un punto absoluto en la línea temporal con segundos con signo y un resto de nanosegundos no negativo.

## API

- `instantNow(): Instant` lee el reloj nativo actual.
- `instantFrom(value: string): Instant` analiza un instante ISO.
- `instantFromEpochMilliseconds(milliseconds: i64): Instant` crea un instante a partir de milisegundos desde Unix Epoch.
- `instantToEpochMilliseconds(value: Instant): i64` convierte un instante a milisegundos desde el epoch.
- `instantToString(value: Instant): string` formatea un instante como texto ISO UTC.
- `instantAddDuration` y `instantSubtractDuration` aplican duraciones de tamaño fijo; las unidades de calendario se rechazan.
- `instantToZonedDateTime(value: Instant, timeZone: TimeZone): ZonedDateTime` asocia un instante con una zona IANA versionada en el repositorio.

```tyrus
import { Duration, Instant, TimeZone, ZonedDateTime, instantAddDuration, instantFrom, instantFromEpochMilliseconds, instantNow, instantToEpochMilliseconds, instantToString, instantToZonedDateTime, timeZone } from "tyrus:temporal";

const now: Instant = instantNow();
const parsed: Instant = instantFrom("2026-07-09T15:30:00Z");
const epoch: Instant = instantFromEpochMilliseconds(0);
const milliseconds: i64 = instantToEpochMilliseconds(epoch); // 0
const text: string = instantToString(epoch); // "1970-01-01T00:00:00Z"
const second: Duration = { years: 0, months: 0, weeks: 0, days: 0, hours: 0, minutes: 0, seconds: 1, milliseconds: 0, microseconds: 0, nanoseconds: 0 };
const later: Instant = instantAddDuration(epoch, second);
const paris: TimeZone = timeZone("Europe/Paris");
const zoned: ZonedDateTime = instantToZonedDateTime(parsed, paris);
```
