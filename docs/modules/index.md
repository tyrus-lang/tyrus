---
title: Native Modules
description: Documentation structure for native modules exposed by rsts.
---

# Native Modules

Native modules expose runtime functionality through stable `rsts:*` import paths.

Native modules are implemented by the rsts compiler and runtime. They should be documented only when their public imports, types, errors, and code generation behavior are stable enough for users to rely on.

## Module Page Pattern

Each native module should use the same page structure:

- Overview page with supported imports and stability status.
- One page per public function, method, enum, or exported type.
- Error behavior and diagnostics when the API can fail.
- Small executable examples once the API is stable.

## Current Modules

- [rsts:fs](./fs/)
- [rsts:http](./http/)

## Stability

The module tree is available now so links and search structure are stable. Individual function pages may still be placeholders when the runtime API is not finalized.
