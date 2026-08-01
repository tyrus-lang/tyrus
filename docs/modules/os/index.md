---
title: tyrus:os
description: Cross-platform operating system identification backed by the tyrus runtime.
---

# tyrus:os

`tyrus:os` exposes cross-platform information about the operating system the compiled binary is running on: platform, architecture, hostname, kernel release, locale, the line-ending constant, the active user, and standard directories. It is read-only and purely informational — process-level information (`pid`, `cwd()`, `memoryUsage()`, etc.) lives on the built-in `process` global instead, documented in [Environment Variables](../../docs/environment.md#process-information).

## Imports

<!-- @include: ../../.fragments/modules/os/imports.md -->

## System Identification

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

## User and Directories

| Export | Signature | Purpose |
|--------|-----------|---------|
| [`userInfo`](./user-info.md) | `() => UserInfo` | The login, home directory, and shell in one call. |
| [`userName`](./user-name.md) | `() => string` | The login name. |
| [`whoami`](./whoami.md) | `() => string?` | The real name (GECOS), not the login. |
| [`homeDir`](./home-dir.md) | `() => string` | The user's home directory. |
| [`cacheDir`](./cache-dir.md) | `() => string` | The user's cache directory. |
| [`configDir`](./config-dir.md) | `() => string` | The user's config directory. |
| [`dataDir`](./data-dir.md) | `() => string` | The user's data directory. |
| [`tempDir`](./temp-dir.md) | `() => string` | The system's temporary directory. |
| [`desktopDir`](./desktop-dir.md) | `() => string?` | The user's desktop directory, if any. |
| [`documentsDir`](./documents-dir.md) | `() => string?` | The user's documents directory, if any. |
| [`appDataDir`](./app-data-dir.md) | `(app: string) => string` | An application-specific subdirectory of `dataDir`. |

See [Interfaces and Enums](./types.md) for the shape of `OsPlatform`, `OsArch`, and `UserInfo`.

::: tip Unresolved values never abort the program
`hostname()`, `release()`, `systemName()`, `userName()`, and every directory function fall back to `"unknown"` or an empty string if the operating system does not report a value. `locale()` and `language()` fall back to `"und"` — the standard "undetermined locale" subtag. `whoami()`, `desktopDir()`, and `documentsDir()` return `string?` because absence is a normal outcome (a headless system, an account with no real name set) — none of these functions can fail the program the way a filesystem error does.
:::

## Example

<!-- @include: ../../.fragments/modules/os/example.md -->
