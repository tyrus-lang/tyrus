---
title: HttpStatus
description: Códigos HTTP nomeados de tyrus:http.
---

# HttpStatus

`HttpStatus` fornece códigos nomeados e estáveis de resposta HTTP. Códigos descontinuados e experimentais são excluídos.

```tyrus
import { HttpStatus } from "tyrus:http";

const status: HttpStatus = HttpStatus.Ok;
const code: i32 = HttpStatus.Created as i32;
```

## Membros

<!-- @include: ../../../.fragments/modules/http/http-status-members.md -->

::: tip Prefira status nomeados
A regra de lint `http-no-raw-status-code` avisa quando replies usam códigos numéricos crus.
:::
