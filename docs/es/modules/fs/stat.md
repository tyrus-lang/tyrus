---
title: stat
description: Gets file statistics.
---

# stat

Returns statistics about a file or directory. If the path does not exist or
cannot be accessed, a zeroed `FileStats` struct is returned (no error thrown).

<SignatureBlock>stat(path: string): FileStats</SignatureBlock>

## Fields

| Field | Type | Description |
|-------|------|-------------|
| `size` | `u64` | File size in bytes. |
| `isFile` | `boolean` | True if the path is a file. |
| `isDirectory` | `boolean` | True if the path is a directory. |
| `isSymlink` | `boolean` | True if the path is a symbolic link. |
| `modified` | `u64` | Last modification time (Unix epoch seconds). |
| `created` | `u64` | Creation time (Unix epoch seconds). |
| `permissions` | `u32` | File permission bits. |

## Example

```tyrus
import { stat } from "tyrus:fs";

const info = stat("./message.txt");
console.log(info.size); // 18
console.log(info.isFile); // true
console.log(info.isDirectory); // false
```
