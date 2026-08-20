---
title: watch
description: Watches a directory for changes.
---

# watch

Starts watching a file or directory for filesystem changes. Returns an `FSWatcher` handle that can be used to stop watching.

## FSWatcher

The `FSWatcher` type has a single method:

- `close(): void` — stops watching and releases all resources.

<SignatureBlock>watch(path: string): FSWatcher throws FsError</SignatureBlock>

## Example

```tyrus
import { watch } from "tyrus:fs";

const watcher = watch("./logs");
// ... file changes happen here ...
watcher.close();
```
