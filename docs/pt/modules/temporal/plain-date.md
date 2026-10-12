---
title: PlainDate
description: Datas de calendário sem hora ou fuso horário.
---

# PlainDate

`PlainDate` representa uma data de calendário sem hora ou fuso horário. Suas operações são imutáveis.

## API

- `plainDateFrom(value: string): Result<PlainDate, TemporalError>` analisa uma data ISO.
- `plainDateFromFields(fields: PlainDate): PlainDate` valida os campos da data.
- `plainDateToString(value: PlainDate): string` formata a data como `YYYY-MM-DD`.
- `plainDateEquals(left, right): boolean` compara datas por valor.
- `plainDateAddDays`, `plainDateAddMonths` e `plainDateAddYears` adicionam unidades de calendário com sinal.
- `plainDateAddDuration` e `plainDateSubtractDuration` aplicam uma `Duration`.
- `plainDateWith(value, fields): PlainDate` retorna uma data com campos substituídos.
- `plainDateUntil` e `plainDateSince` retornam diferenças em `Duration`.
- `plainDateUntilWithOptions` e `plainDateSinceWithOptions` aceitam `largestUnit`, `smallestUnit`, `roundingIncrement` e `roundingMode`.
- `plainDateDayOfWeek` e `plainDateDayOfYear` retornam consultas do calendário.

<!-- @include: ../../../.fragments/modules/temporal/plain-date/api.md -->
