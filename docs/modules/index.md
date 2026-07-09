---
title: Native Modules
description: Documentation structure for native modules exposed by rsts.
---

# Native Modules

Native modules expose runtime functionality through stable `rsts:*` import paths.

## Module Page Pattern

Each native module should use the same page structure:

- Overview page with supported imports and stability status.
- One page per public function, method, enum, or exported type.
- Error behavior and diagnostics when the API can fail.
- Small executable examples once the API is stable.

## Current Modules

- [rsts:fs](./fs/)
- [rsts:http](./http/)
