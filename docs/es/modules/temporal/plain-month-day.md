---
title: PlainMonthDay
description: Valores recurrentes de mes y día.
---

# PlainMonthDay

`PlainMonthDay` representa un mes y día recurrentes. La validación usa el año bisiesto 1972 para mantener representable el 29 de febrero.

```tyrus
import { PlainDate, PlainMonthDay, plainMonthDayFrom, plainMonthDayToPlainDate, plainMonthDayToString } from "tyrus:temporal";

const birthday: PlainMonthDay = plainMonthDayFrom("02-29");
const text: string = plainMonthDayToString(birthday); // "02-29"
const date: PlainDate = plainMonthDayToPlainDate(birthday, 2028); // 2028-02-29
```
