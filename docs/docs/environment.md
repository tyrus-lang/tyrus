---
title: Environment Variables
description: Typed .env files, validation, diagnostics, sealed env artifacts, and process.env access.
---

# Environment Variables

When `tyrus.json` sets `security.envFile`, the compiler reads that `.env` file and exposes variables through `process.env` with static types. The binary does not embed secrets. The compiler and Language Server share the same analysis.

## Configuration

<!-- @include: ../.fragments/docs/config.md -->

## Typed .env

<!-- @include: ../.fragments/docs/typed-env.md -->

The parser splits at the first `=`, requires a value, strips optional quotes, supports `${VAR}` interpolation, ignores comments and blank lines, accepts `export KEY=value`, and treats inline `#` as part of the value. Every variable must have `@type`, either raw or commented as `# @type(...)` for compatibility with other `.env` loaders.

## Access

<!-- @include: ../.fragments/docs/access.md -->

Member access and destructuring are typed from the `.env` declaration. Indexed access such as `process.env["PORT"]` is rejected so the compiler can keep static guarantees.

## Command-line Arguments

`process.argv` is the process arguments as a `string[]`. A Tyrus program is the executable, so index `0` is the program's own path and the user's arguments start at index `1`.

<!-- @include: ../.fragments/docs/environment/argv.md -->

Run it with `tyrus run -- tyrus`; arguments after `--` go to the program instead of to the compiler. Reading an argument that may be absent stays explicit, because `at()` returns `string?`.

::: warning Index 0 is the program, not an interpreter
A compiled binary has no interpreter in front of it, so the user's first argument is at index `1`. Code ported from a runtime where index `0` is the interpreter and index `1` is the script needs `slice(1)` here, not `slice(2)`.
:::

## Process Information

`process.pid` and `process.ppid` are the current process's own PID and its parent's PID, both `u32`. `process.cwd()` returns the current working directory as a `string`. `process.uptime()` returns how many milliseconds the process has been running, as a `u64`. `process.memoryUsage()` returns a `MemoryInfo` with the process's resident set size in bytes (`rss: u64`) — tyrus compiles to native code and allocates through the libc allocator directly, so there is no separate managed heap to report the way Node does on V8. `process.cpuUsage()` returns a `CpuUsage` with cumulative user/system CPU time in microseconds since the process started (`user: u64`, `system: u64`), matching Node's real `process.cpuUsage()` rather than an instantaneous percentage; on non-Unix targets it returns `{ user: 0, system: 0 }`.

<!-- @include: ../.fragments/docs/environment/process-info.md -->

`process.exit(code)` ends the program immediately with an explicit exit code (an `i32`); its type is `never`, so statements after it are unreachable. A program that returns normally exits with `0`.

## Diagnostics

Common diagnostics include `env-missing-type`, `env-missing-value`, `env-unknown-type`, `env-undefined-reference`, `env-cyclic-reference`, `env-export-raw-decorator`, `env-index-access`, `env-syntax`, `env-duplicate-variable`, `env-value-invalid`, `env-undeclared-variable`, `env-not-configured`, `env-invalid-process-use`, and `env-file-missing`.

A `.env` diagnostic never prints the value it rejects. It names the variable and the rule that failed, and its code frame shows the value as `<redacted>` — not a mask of the same width, which would still publish how many characters the secret has. A failing build writes its diagnostics straight into a CI log, and the code frame prints the line it points at, so a careful message alone would not be enough.

## Runtime Resolution

Runtime values resolve in this order: the real process environment wins, and the `.env` file is the fallback. Startup validates presence, `@type`, and compatible Validator Decorations before user code runs. Failures print to stderr and exit non-zero.

## Reserved Variables

`TYRUS_WORKER_THREADS` is read by the runtime itself, not by your program. It sets how many worker threads the asynchronous runtime may use, and overrides `runtime.workerThreads` from `tyrus.json` — a deployment can shrink a program to the machine it landed on without rebuilding it. When neither is set, the runtime uses one worker per logical CPU.

A value that is not a positive integer is ignored with a warning on stderr rather than being fatal, and a count well above the detected number of logical CPUs is honoured but also reported, since oversubscribing the machine is occasionally deliberate.

`TYRUS_REPORT_PENDING_TASKS=1` asks the runtime to report, on stderr, how many asynchronous tasks were still pending when `main` finished. It is off by default because a correct program can end with pending tasks by design; turn it on when a task seems not to have run at all.

## Sealed Env

Set `security.envSealed` to `true` to encrypt the env source into `target/.env.sealed` with `age`. The generated binary then requires `.env.sealed` next to the executable and rejects mismatched fingerprints or keys. Use `tyrus build --rotate-seal-key` to generate a new key pair and reseal.

## .env.example

Tyrus automatically maintains a safe `<envFile>.example` mirror next to the env file. Whenever you add, remove, or rename a variable in `.env`, Tyrus mirrors the change in `.env.example` — keeping order and decorators while clearing values after `=`. This file is intended to be committed so the team knows which variables are required without exposing their values.
