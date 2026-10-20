---
title: Processes
description: Start external programs and transport their standard streams progressively.
---

# Processes

`tyrus:process` starts an external program without a shell and exposes its standard input, output, and error descriptors as bounded byte streams.

## Imports

<!-- @include: ../../.fragments/modules/process/api.md -->

`exec(command, args?)` does not interpret quoting, pipes, redirects, or other shell syntax. Pass each argument as one `string` element.

## Current Process

The ambient `process` namespace exposes command-line arguments and information about the running Tyrus process.

`process.argv` is the process arguments as a `string[]`. A Tyrus program is the executable, so index `0` is the program's own path and the user's arguments start at index `1`.

<!-- @include: ../../.fragments/docs/environment/argv.md -->

Run it with `tyrus run -- tyrus`; arguments after `--` go to the program instead of to the compiler. Reading an argument that may be absent stays explicit, because `at()` returns `string?`.

::: warning Index 0 is the program, not an interpreter
A compiled binary has no interpreter in front of it, so the user's first argument is at index `1`. Code ported from a runtime where index `0` is the interpreter and index `1` is the script needs `slice(1)` here, not `slice(2)`.
:::

`process.pid` and `process.ppid` are the current process's own PID and its parent's PID, both `u32`. `process.cwd()` returns the current working directory as a `string`. `process.uptime()` returns how many milliseconds the process has been running, as a `u64`. `process.memoryUsage()` returns a `MemoryInfo` with the process's resident set size in bytes (`rss: u64`). `process.cpuUsage()` returns a `CpuUsage` with cumulative user/system CPU time in microseconds since the process started (`user: u64`, `system: u64`); on non-Unix targets it returns `{ user: 0, system: 0 }`.

<!-- @include: ../../.fragments/docs/environment/process-info.md -->

`process.exit(code)` ends the program immediately with an explicit exit code (an `i32`); its type is `never`, so statements after it are unreachable. A program that returns normally exits with `0`.

## Exported items

| Item | Signature | Purpose |
| --- | --- | --- |
| [`exec`](./exec.md) | `(command: string, args?: string[]) => Result<ChildProcess, ProcessError>` | Starts a program without a shell. |
| [`ChildProcess`](./child-process.md) | `pid`, `stdin`, `stdout`, `stderr`, `wait()`, `kill()` | Controls a child and its standard streams. |
| [`ProcessError`](./errors.md) | `code: string, message: string` | Describes a recoverable process failure. |

## Child lifecycle

`child.wait()` returns `Promise<Result<i32, ProcessError>>`. A non-zero exit code is a normal `Ok` value, while a wait failure is returned as `Err`. `child.kill()` returns `Promise<Result<void, ProcessError>>`; output streams remain readable so accepted bytes can drain after a successful request.

`stdin.close()` sends EOF only to standard input. `stdout` and `stderr` are independent `ReadableStream<u8[]>` values and preserve every byte, including zero bytes.

Releasing the final `ChildProcess` handle terminates and reaps a child that is still running, so an abandoned handle does not leave an orphan process or zombie behind.

## Backpressure

Each descriptor uses a 256 KiB bounded buffer and produces chunks of at most 64 KiB. A slow consumer pauses reading that descriptor instead of accumulating the process output in memory. Use `pipeTo()` to forward bytes to a file or another native destination.

## Errors

`ProcessError` has stable `code` and readable `message` fields. `exec`, `wait()` and `kill()` return it in `Err` for recoverable start, wait, and termination failures. Output on `stderr`, partial output, and a non-zero exit code are not `ProcessError` values.

::: warning Playground availability
`tyrus:process` requires operating-system process access and is not available in sandboxed builds.
:::
