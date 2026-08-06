---
title: appendFile
description: Append data to a file asynchronously through the native tyrus:fs module.
---

# appendFile

`appendFile` appends string data to a file. If the file does not exist, it is created.

<!-- @include: ../../.fragments/modules/fs/append-file/basic-usage.md -->

## Signature

```typescript
function appendFile(path: string, data: string): Promise<void>
    throws FsError
```

## Error Handling

If the file cannot be appended to, the returned promise is rejected with an `FsError`. Catch it with `try`/`catch`:

<!-- @include: ../../.fragments/modules/fs/append-file/error-handling.md -->
