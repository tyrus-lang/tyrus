---
title: diff
description: Compares two files or directories.
---

# diff

Compares two files or directories and returns a `DiffResult` describing the
differences.

<SignatureBlock>diff(path1: string, path2: string): DiffResult throws FsError</SignatureBlock>

## DiffResult fields

| Field | Type | Description |
|-------|------|-------------|
| `added` | `string[]` | Files present in path1 but not path2. |
| `removed` | `string[]` | Files present in path2 but not path1. |
| `modified` | `string[]` | Files present in both but with different contents. |
| `unchanged` | `string[]` | Files present in both with identical contents. |

## Example

```tyrus
import { diff } from "tyrus:fs";

const result = diff("./dir1", "./dir2");
console.log(result.added); // ["new.txt"]
console.log(result.removed); // ["old.txt"]
console.log(result.modified); // ["changed.txt"]
console.log(result.unchanged); // ["same.txt"]
```
