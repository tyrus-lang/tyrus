---
title: Linter
description: Overview of rsts lint commands, fixes, configuration, and diagnostics.
---

# Linter

The rsts linter reports style, safety, and architecture diagnostics that are separate from compiler errors.

## Commands

```bash
rsts lint
rsts lint --fix
rsts lint --format json
rsts lint --max-warnings 0
rsts lint --explain no-unused-variable
rsts lint --init
rsts lint --default
```

`--fix` applies deterministic safe fixes and then re-runs linting. `--format json` emits machine-readable reports. `--max-warnings` exits non-zero when the warning count exceeds the configured limit. `--init` merges missing rules into `rsts-lint.json`; `--default` resets the file to default severities.

## Diagnostics

Lint diagnostics should use stable rule names, precise source ranges, actionable help, and quick fixes when a deterministic edit exists.

## API Target Defaults

Projects created with `rsts new --target api` receive API-oriented lint defaults so generated HTTP code follows the architecture conventions used by the compiler and runtime.
