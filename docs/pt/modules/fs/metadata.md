---
title: metadata
description: Gets detailed file metadata.
---

# metadata

<SignatureBlock>metadata(path: string): Metadata throws FsError</SignatureBlock>

Returns detailed metadata about a file or directory. Unlike `stat`, this
function follows symbolic links and throws an `FsError` on failure.

## Fields

| Field | Type | Description |
|-------|------|-------------|
| `size` | `u64` | File size in bytes. |
| `isFile` | `boolean` | True if the path is a file. |
| `isDirectory` | `boolean` | True if the path is a directory. |
| `isSymlink` | `boolean` | True if the path is a symbolic link. |
| `modified` | `u64` | Last modification time (Unix epoch seconds). |
| `created` | `u64` | Creation time (Unix epoch seconds). |
| `accessed` | `u64` | Last access time (Unix epoch seconds). |
| `permissions` | `u32` | File permission bits. |
| `uid` | `u32` | User ID of the file owner. |
| `gid` | `u32` | Group ID of the file owner. |
| `mode` | `u32` | File type and permission mode. |

## Error handling

```tyrus
import { metadata, type FsError } from "tyrus:fs";

try {
    const info = metadata("/nonexistent");
    console.log(info.size);
} catch (e: FsError) {
    console.log(e.code); // "ERR_FS_METADATA_FAILED"
    console.log(e.message);
}
```
