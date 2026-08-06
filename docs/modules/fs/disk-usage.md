---
title: diskUsage
description: Gets disk usage information.
---

# diskUsage

<SignatureBlock>diskUsage(path: string): DiskUsage throws FsError</SignatureBlock>

Returns disk usage information for the filesystem containing the given path.

## Fields

| Field | Type | Description |
|-------|------|-------------|
| `total` | `u64` | Total disk space in bytes. |
| `used` | `u64` | Used disk space in bytes. |
| `free` | `u64` | Free disk space in bytes. |

## Example

```tyrus
import { diskUsage } from "tyrus:fs";

const usage = diskUsage(".");
console.log(usage.total); // e.g. 500107862016
console.log(usage.used); // e.g. 250053931008
console.log(usage.free); // e.g. 249850901760
```
