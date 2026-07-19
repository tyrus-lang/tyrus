---
title: Environment Variables
description: Typed .env files, validation, diagnostics, sealed env artifacts, and process.env access.
---

# Environment Variables

When `tyrus.json` sets `security.envFile`, the compiler reads that `.env` file and exposes variables through `process.env` with static types. The binary does not embed secrets. The compiler and Language Server share the same analysis.

## Configuration

```json
{
  "security": {
    "envFile": ".env",
    "envSealed": false
  }
}
```

## Typed .env

```dotenv
@type(string)
@in(["development", "production", "test", "staging"])
TYRUS_ENV=development

@type(u32)
@port("PORT must be a registered port between 1024 and 49151")
PORT=3000

@type(string)
SECRET=key=with=multiple=equals
```

The parser splits at the first `=`, requires a value, strips optional quotes, supports `${VAR}` interpolation, ignores comments and blank lines, accepts `export KEY=value`, and treats inline `#` as part of the value. Every variable must have `@type`, either raw or commented as `# @type(...)` for compatibility with other `.env` loaders.

## Access

```tyrus
const environment = process.env.TYRUS_ENV;
const port = process.env.PORT;
const { TYRUS_ENV, PORT } = process.env;
console.log(`[${environment}] listening on ${port}`); // "[development] listening on 3000"
```

Member access and destructuring are typed from the `.env` declaration. Indexed access such as `process.env["PORT"]` is rejected so the compiler can keep static guarantees.

## Command-line Arguments

`process.argv` is the process arguments as a `string[]`. A tyrus program is the executable, so index `0` is the program's own path and the user's arguments start at index `1`.

<!-- @include: ../.fragments/docs/environment/argv.md -->

Run it with `tyrus run -- tyrus`; arguments after `--` go to the program instead of to the compiler. Reading an argument that may be absent stays explicit, because `at()` returns `string?`.

::: warning Index 0 is the program, not an interpreter
A compiled binary has no interpreter in front of it, so the user's first argument is at index `1`. Code ported from a runtime where index `0` is the interpreter and index `1` is the script needs `slice(1)` here, not `slice(2)`.
:::

## Diagnostics

Common diagnostics include `env-missing-type`, `env-missing-value`, `env-unknown-type`, `env-undefined-reference`, `env-cyclic-reference`, `env-export-raw-decorator`, `env-index-access`, `env-syntax`, `env-duplicate-variable`, `env-value-invalid`, `env-undeclared-variable`, `env-not-configured`, `env-invalid-process-use`, and `env-file-missing`.

A `.env` diagnostic never prints the value it rejects. It names the variable and the rule that failed, and its code frame shows the value as `<redacted>` — not a mask of the same width, which would still publish how many characters the secret has. A failing build writes its diagnostics straight into a CI log, and the code frame prints the line it points at, so a careful message alone would not be enough.

## Runtime Resolution

Runtime values resolve in this order: the real process environment wins, and the `.env` file is the fallback. Startup validates presence, `@type`, and compatible Validator Decorations before user code runs. Failures print to stderr and exit non-zero.

## Sealed Env

Set `security.envSealed` to `true` to encrypt the env source into `target/.env.sealed` with `age`. The generated binary then requires `.env.sealed` next to the executable and rejects mismatched fingerprints or keys. Use `tyrus build --rotate-seal-key` to generate a new key pair and reseal.

## .env.example

tyrus keeps a safe `<envFile>.example` mirror next to the env file, preserving order and decorators while clearing values after `=`. This file is intended to be committed.
