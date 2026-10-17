---
title: revealInFolder
description: Open the platform's file manager at a path's containing directory through the native tyrus:os module.
---

# revealInFolder

`revealInFolder` opens the platform's file manager at `path`'s containing directory (or at `path` itself, if it is already a directory).

<SignatureBlock label="Signature">revealInFolder(path: string): void</SignatureBlock>



<!-- @include: ../../.fragments/modules/os/usage-reveal-in-folder.md -->
::: tip Best effort, not a guaranteed selection
Unlike a native Explorer/Finder integration, this does not guarantee `path` itself ends up pre-selected, no cross-platform crate exposes that, and each desktop's "select in file manager" mechanism is a different, undocumented command-line flag. On a headless machine, or if no file manager is registered, this is a silent no-op rather than an error.
:::
