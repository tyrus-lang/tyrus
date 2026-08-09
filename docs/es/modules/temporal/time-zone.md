---
title: TimeZone
description: El enum IANA versionado en el repositorio y su resolvedor.
---

# TimeZone

`TimeZone` es un enum cerrado generado desde el catálogo IANA versionado en el repositorio. `timeZone` acepta un identificador IANA y valida que la base de datos del runtime lo proporcione.

```tyrus
import { TimeZone, timeZone } from "tyrus:temporal";

const paris: TimeZone = timeZone("Europe/Paris");
const saoPaulo: TimeZone = timeZone("America/Sao_Paulo");
```
