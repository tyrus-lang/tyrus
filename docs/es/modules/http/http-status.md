---
title: HttpStatus
description: Códigos HTTP nombrados de tyrus:http.
---

# HttpStatus

`HttpStatus` proporciona códigos de estado HTTP estables y nombrados. Se excluyen los códigos obsoletos y experimentales.

```tyrus
import { HttpStatus } from "tyrus:http";

const status: HttpStatus = HttpStatus.Ok;
const code: i32 = HttpStatus.Created as i32;
```

## Miembros

<!-- @include: ../../../.fragments/modules/http/http-status-members.md -->

::: tip Prefiere status nombrados
La regla de lint `http-no-raw-status-code` avisa cuando replies usan códigos numéricos crudos.
:::
