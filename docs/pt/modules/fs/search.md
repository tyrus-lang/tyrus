---
title: search
description: Searches for files matching a pattern.
---

# search

<SignatureBlock>search(pattern: string, options?: SearchOptions): string[] throws FsError</SignatureBlock>

Searches for files matching a glob pattern, optionally recursively.

## Options

`SearchOptions` is an interface with two optional fields:

- `recursive?: boolean` — when `true`, searches subdirectories recursively.
  Defaults to `false`.
- `maxResults?: u32` — maximum number of results to return. Defaults to no
  limit.

## Example

```tyrus
import { search } from "tyrus:fs";

const matches = search("*.txt", { recursive: true, maxResults: 100 });
```
