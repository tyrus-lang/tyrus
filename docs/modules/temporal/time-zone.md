---
title: TimeZone
description: The checked-in IANA time-zone enum and resolver.
---

# TimeZone

`TimeZone` is a closed enum generated from the checked-in IANA catalog. `timeZone` accepts an IANA identifier and validates that the runtime database provides it.

```tyrus
import { TimeZone, timeZone } from "tyrus:temporal";

const paris: TimeZone = timeZone("Europe/Paris");
const saoPaulo: TimeZone = timeZone("America/Sao_Paulo");
```
