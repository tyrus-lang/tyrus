---
title: Formatter
description: Overview of the rsts formatter and formatting configuration.
---

# Formatter

The rsts formatter normalizes source files according to project configuration.

## Configuration

Formatting options are documented in the repository `RSTS-FMT.md` file and should be mirrored here as the documentation site matures.

## Commands

```bash
rsts fmt
rsts fmt --check
rsts fmt --stdout src/main.rsts
rsts fmt --init
rsts fmt --default
```

`--check` reports whether files are already formatted. `--stdout` prints formatted output for explicit paths. `--init` adds missing options to `rsts-fmt.json` while preserving existing values. `--default` resets `rsts-fmt.json` to default values.

## Status

The formatter is part of the repository tooling and should stay documented alongside `RSTS-FMT.md` until the website becomes the canonical user-facing reference.
