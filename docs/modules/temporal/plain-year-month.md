---
title: PlainYearMonth
description: Calendar year and month values.
---

# PlainYearMonth

`PlainYearMonth` represents a calendar year and month without a day, time, or time zone.

```tyrus
import { PlainYearMonth, plainYearMonthAdd, plainYearMonthFrom, plainYearMonthToString } from "tyrus:temporal";

const value: PlainYearMonth = plainYearMonthFrom("2026-07");
const next: PlainYearMonth = plainYearMonthAdd(value, 6);
const text: string = plainYearMonthToString(next); // "2027-01"
```
