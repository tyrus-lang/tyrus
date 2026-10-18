---
title: Process APIs
description: Command-line arguments and information about the current Tyrus process.
---

# Process APIs

Tyrus exposes command-line arguments and process information through the `process` namespace.

## Command-line Arguments

`process.argv` is the process arguments as a `string[]`. A Tyrus program is the executable, so index `0` is the program's own path and the user's arguments start at index `1`.

<!-- @include: ../.fragments/docs/environment/argv.md -->

Run it with `tyrus run -- tyrus`; arguments after `--` go to the program instead of to the compiler. Reading an argument that may be absent stays explicit, because `at()` returns `string?`.

::: warning Index 0 is the program, not an interpreter
A compiled binary has no interpreter in front of it, so the user's first argument is at index `1`. Code ported from a runtime where index `0` is the interpreter and index `1` is the script needs `slice(1)` here, not `slice(2)`.
:::

## Process Information

`process.pid` and `process.ppid` are the current process's own PID and its parent's PID, both `u32`. `process.cwd()` returns the current working directory as a `string`. `process.uptime()` returns how many milliseconds the process has been running, as a `u64`. `process.memoryUsage()` returns a `MemoryInfo` with the process's resident set size in bytes (`rss: u64`), tyrus compiles to native code and allocates through the libc allocator directly, so there is no separate managed heap to report the way Node does on V8. `process.cpuUsage()` returns a `CpuUsage` with cumulative user/system CPU time in microseconds since the process started (`user: u64`, `system: u64`), matching Node's real `process.cpuUsage()` rather than an instantaneous percentage; on non-Unix targets it returns `{ user: 0, system: 0 }`.

<!-- @include: ../.fragments/docs/environment/process-info.md -->

`process.exit(code)` ends the program immediately with an explicit exit code (an `i32`); its type is `never`, so statements after it are unreachable. A program that returns normally exits with `0`.
