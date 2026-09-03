---
title: HttpStatus
description: Named HTTP status codes from tyrus:http.
---

# HttpStatus

`HttpStatus` provides named stable HTTP response status codes. Deprecated and experimental codes are excluded.

```tyrus
import { HttpStatus } from "tyrus:http";

const status: HttpStatus = HttpStatus.Ok;
const code: i32 = HttpStatus.Created as i32;
```

## Members

<!-- @include: ../../.fragments/modules/http/http-status-members.md -->

::: tip Prefer named status values
The `http-no-raw-status-code` lint rule warns when replies use raw numeric status codes.
:::
