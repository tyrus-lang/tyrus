---
title: PlainMonthDay
description: Recurring month and day values.
---

# PlainMonthDay

`PlainMonthDay` represents a recurring month and day. Validation uses leap year 1972 so February 29 remains representable.

```tyrus
import { PlainDate, PlainMonthDay, plainMonthDayFrom, plainMonthDayToPlainDate, plainMonthDayToString } from "tyrus:temporal";

const birthday: PlainMonthDay = plainMonthDayFrom("02-29");
const text: string = plainMonthDayToString(birthday); // "02-29"
const date: PlainDate = plainMonthDayToPlainDate(birthday, 2028); // 2028-02-29
```
