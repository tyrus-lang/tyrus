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
| `platform` | `() => OsPlatform` | The target platform: `OsPlatform.Linux`, `.MacOS`, `.Windows`, or `.Other`. |
| `arch` | `() => OsArch` | The target CPU architecture: `OsArch.X86_64`, `.Aarch64`, `.X86`, `.Arm`, or `.Other`. |
| `EOL` | `string` | The native line-ending constant: `"\r\n"` on Windows, `"\n"` elsewhere. |
| `hostname` | `() => string` | The machine's network hostname. |
| `release` | `() => string` | The kernel release/build version (e.g. `"6.8.0-generic"`). |
| `systemName` | `() => string` | The POSIX-style (`uname -s`) system name: `"Linux"`, `"Darwin"`, or `"Windows"`. |
| `locale` | `() => string` | The current locale tag (e.g. `"en-US"`, `"pt-BR"`). |
| `language` | `() => string` | The current locale's language subtag (e.g. `"en"`, `"pt"`). |

`platform()` and `arch()` reflect the target this binary was compiled for, not a runtime guess. `systemName()` is deliberately not `release`/`hostname`'s Linux distribution name — it is the kernel's own POSIX name, matching Node's `os.type()`.

::: tip Unresolved values never abort the program
`hostname()`, `release()`, and `systemName()` fall back to `"unknown"` if the operating system does not report a value. `locale()` and `language()` fall back to `"und"` — the standard "undetermined locale" subtag — if the OS-reported locale cannot be read. None of these functions can fail the program the way a filesystem error does.
:::

`EOL` is a native constant, not a function call: it resolves to a fixed value when the compiler itself was built, so referencing it never involves a runtime lookup.

## Example

<!-- @include: ../../.fragments/modules/os/example.md -->
