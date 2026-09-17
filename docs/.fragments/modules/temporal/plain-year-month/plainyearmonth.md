```tyrus
import { PlainYearMonth, plainYearMonthAdd, plainYearMonthFrom, plainYearMonthToString } from "tyrus:temporal";

const value: PlainYearMonth = plainYearMonthFrom("2026-07");
const next: PlainYearMonth = plainYearMonthAdd(value, 6);
const text: string = plainYearMonthToString(next); // "2027-01"
```
