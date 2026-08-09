---
title: PlainDate
description: Datas de calendário sem hora ou fuso horário.
---

# PlainDate

`PlainDate` representa uma data de calendário sem hora ou fuso horário. Suas operações são imutáveis.

## API

- `plainDateFrom(value: string): PlainDate` analisa uma data ISO.
- `plainDateFromFields(fields: PlainDate): PlainDate` valida os campos da data.
- `plainDateToString(value: PlainDate): string` formata a data como `YYYY-MM-DD`.
- `plainDateEquals(left, right): boolean` compara datas por valor.
- `plainDateAddDays`, `plainDateAddMonths` e `plainDateAddYears` adicionam unidades de calendário com sinal.
- `plainDateAddDuration` e `plainDateSubtractDuration` aplicam uma `Duration`.
- `plainDateWith(value, fields): PlainDate` retorna uma data com campos substituídos.
- `plainDateUntil` e `plainDateSince` retornam diferenças em `Duration`.
- `plainDateUntilWithOptions` e `plainDateSinceWithOptions` aceitam `largestUnit`, `smallestUnit`, `roundingIncrement` e `roundingMode`.
- `plainDateDayOfWeek` e `plainDateDayOfYear` retornam consultas do calendário.

```tyrus
import { Duration, PlainDate, plainDateAddDays, plainDateFrom, plainDateSince, plainDateSubtractDuration, plainDateToString, plainDateUntil, plainDateUntilWithOptions, plainDateWith } from "tyrus:temporal";

const date: PlainDate = plainDateFrom("2026-07-09");
const text: string = plainDateToString(date); // "2026-07-09"
const next: PlainDate = plainDateAddDays(date, 1);
const holiday: PlainDate = plainDateWith(date, { year: 2026, month: 12, day: 25 });
const duration: Duration = { years: 0, months: 0, weeks: 0, days: 1, hours: 0, minutes: 0, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 };
const difference: Duration = plainDateUntil(date, next);
const elapsed: Duration = plainDateSince(next, date);
const previous: PlainDate = plainDateSubtractDuration(date, duration);
const rounded: Duration = plainDateUntilWithOptions(date, next, "days", "days", 1, "trunc"); // 1 day
```
