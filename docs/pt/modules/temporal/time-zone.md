---
title: TimeZone
description: O enum IANA versionado no repositório e seu resolvedor.
---

# TimeZone

`TimeZone` é um enum fechado gerado a partir do catálogo IANA versionado no repositório. `timeZone` aceita um identificador IANA e valida se o banco de dados do runtime o fornece.

```tyrus
import { TimeZone, timeZone } from "tyrus:temporal";

const paris: TimeZone = timeZone("Europe/Paris");
const saoPaulo: TimeZone = timeZone("America/Sao_Paulo");
```
