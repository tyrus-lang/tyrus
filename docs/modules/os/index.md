---
title: tyrus:os
description: Cross-platform operating system identification backed by the tyrus runtime.
---

# tyrus:os

`tyrus:os` exposes cross-platform information about the operating system the compiled binary is running on: platform, architecture, hostname, kernel release, locale, and the line-ending constant. It is read-only and purely informational — process-level information (`pid`, `cwd()`, `memoryUsage()`, etc.) lives on the built-in `process` global instead, documented in [Environment Variables](../../docs/environment.md#process-information).

## Imports

<!-- @include: ../../.fragments/modules/os/imports.md -->

## Functions and Constants

| Export | Signature | Purpose |
|--------|-----------|---------|
| [`platform`](./platform.md) | `() => OsPlatform` | The target platform. |
| [`arch`](./arch.md) | `() => OsArch` | The target CPU architecture. |
| [`EOL`](./eol.md) | `string` | The native line-ending constant. |
| [`hostname`](./hostname.md) | `() => string` | The machine's network hostname. |
| [`release`](./release.md) | `() => string` | The kernel release/build version. |
| [`systemName`](./system-name.md) | `() => string` | The POSIX-style (`uname -s`) system name. |
| [`locale`](./locale.md) | `() => string` | The current locale tag. |
| [`language`](./language.md) | `() => string` | The current locale's language subtag. |

See [`OsPlatform` and `OsArch`](./types.md) for the enum members `platform()`/`arch()` return.

::: tip Unresolved values never abort the program
`hostname()`, `release()`, and `systemName()` fall back to `"unknown"` if the operating system does not report a value. `locale()` and `language()` fall back to `"und"` — the standard "undetermined locale" subtag — if the OS-reported locale cannot be read. None of these functions can fail the program the way a filesystem error does.
:::

## Example

<!-- @include: ../../.fragments/modules/os/example.md -->
