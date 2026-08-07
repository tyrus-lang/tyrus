---
title: Instant
description: Pontos absolutos na linha do tempo do tyrus.
---

# Instant

`Instant` representa um ponto absoluto na linha do tempo com segundos com sinal e um resto de nanossegundos não negativo.

## API

- `instantNow(): Instant` lê o relógio nativo atual.
- `instantFrom(value: string): Instant` analisa um instante ISO.
- `instantFromEpochMilliseconds(milliseconds: i64): Instant` cria um instante a partir de milissegundos desde o Unix Epoch.
- `instantToEpochMilliseconds(value: Instant): i64` converte um instante para milissegundos desde o epoch.
- `instantToString(value: Instant): string` formata um instante como texto ISO UTC.
- `instantAddDuration` e `instantSubtractDuration` aplicam durações de tamanho fixo; unidades de calendário são rejeitadas.
- `instantToZonedDateTime(value: Instant, timeZone: TimeZone): ZonedDateTime` associa um instante a um fuso IANA versionado no repositório.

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
