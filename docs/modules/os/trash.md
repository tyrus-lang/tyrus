---
title: trash
description: Move a path to the platform trash or recycle bin through the native tyrus:os module.
---

# trash

`trash` moves `path` to the platform trash/recycle bin — recoverable, unlike deleting it outright.

<!-- @include: ../../.fragments/modules/os/usage-trash.md -->

## Signature

```tyrus
trash(path: string): void throws OsError
```

Throws `OsError` (`code: "ERR_OS_TRASH_FAILED"`) if `path` does not exist or cannot be moved to the trash. See [Interfaces and Enums](./types.md) for `OsError`'s fields.
