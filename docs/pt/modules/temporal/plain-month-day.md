---
title: PlainMonthDay
description: Valores recorrentes de mês e dia.
---

# PlainMonthDay

`PlainMonthDay` representa um mês e dia recorrentes. A validação usa o ano bissexto 1972 para manter o dia 29 de fevereiro representável.

```tyrus
import { PlainDate, PlainMonthDay, plainMonthDayFrom, plainMonthDayToPlainDate, plainMonthDayToString } from "tyrus:temporal";

const birthday: PlainMonthDay = plainMonthDayFrom("02-29");
const text: string = plainMonthDayToString(birthday); // "02-29"
const date: PlainDate = plainMonthDayToPlainDate(birthday, 2028); // 2028-02-29
```
