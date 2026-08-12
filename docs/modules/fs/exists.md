---
title: exists
description: Check whether a path exists through the native tyrus:fs module.
---

# exists

`exists` checks whether a path exists on the filesystem and returns a `boolean`. Unlike other `fs` functions, `exists` never throws — it returns `false` for any error (missing file, permission denied, etc.).

<!-- @include: ../../.fragments/modules/fs/exists/basic-usage.md -->

## Signature

<SignatureBlock>exists(path: string): boolean</SignatureBlock>

## Notes

`exists` is the only `fs` function that does not throw. Use it to guard other calls when you want to avoid `try`/`catch`:

<!-- @include: ../../.fragments/modules/fs/exists/with-explicit-types.md -->
