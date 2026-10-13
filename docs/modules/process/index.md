---
title: Processes
description: Start external programs and transport their standard streams progressively.
---

# Processes

`tyrus:process` starts an external program without a shell and exposes its standard input, output, and error descriptors as bounded byte streams.

## Imports

<!-- @include: ../../.fragments/modules/process/api.md -->

`exec(command, args?)` does not interpret quoting, pipes, redirects, or other shell syntax. Pass each argument as one `string` element.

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
