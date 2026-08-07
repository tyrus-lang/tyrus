---
title: PlainYearMonth
description: Valores de año y mes del calendario.
---

# PlainYearMonth

`PlainYearMonth` representa un año y mes del calendario sin día, hora ni zona horaria.

```tyrus
import { PlainYearMonth, plainYearMonthAdd, plainYearMonthFrom, plainYearMonthToString } from "tyrus:temporal";

const value: PlainYearMonth = plainYearMonthFrom("2026-07");
const next: PlainYearMonth = plainYearMonthAdd(value, 6);
const text: string = plainYearMonthToString(next); // "2027-01"
```
