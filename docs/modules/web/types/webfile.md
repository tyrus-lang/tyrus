---
title: Type WebFile
description: A file the visitor chose or dropped on the page.
---

# WebFile

A file the visitor chose in an `<input type="file">` or dropped on the page, read from [`EventTarget`](./eventtarget.md) `files` or [`DataTransfer`](./datatransfer.md) `files`:

| Field | Type | Description |
|-------|------|-------------|
| `name` | `string` | File name, without the folder. |
| `type` | `string` | Media type, such as `"image/png"`, or an empty string when unknown. |
| `size` | `i64` | Size in bytes. |
| `lastModified` | `i64` | Last change, in milliseconds since 1970. |

<!-- @include: ../../../.fragments/modules/web/types/webfile.md -->
