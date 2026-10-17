---
title: Project Configuration
description: Project structure, tyrus.json, documentation scripts, and release workflow.
---

# Project Configuration

A generated tyrus project has a small manifest, an entry point, optional typed environment files, and a `target/` directory for generated artifacts.

## Project Structure

<!-- @include: ../.fragments/docs/configuration-project-structure.md -->

`src/main.tyr` is the required entry file and must declare `const main = (): void => { ... };`. The path and function signature are fixed. `target/<name>.ll` is generated LLVM IR. `target/<name>` is the compiled native binary.

## tyrus.json

<!-- @include: ../.fragments/docs/configuration-tyrus-json.md -->

`project` describes package metadata. `build.optimize` selects the default optimization mode. `development.https` makes a server started without `tls` serve HTTPS on `localhost` while the program runs with `TYRUS_ENV=development`, and does nothing in any other environment; see [createRouter](../modules/http/create-router.md). `runtime.workerThreads` limits how many worker threads the asynchronous runtime may use, and defaults to the number of logical CPUs when omitted. `security.envFile` enables typed environment analysis. `security.envSealed` switches runtime environment loading to an encrypted sealed artifact.

`scripts` maps project script names to shell commands. Add a custom script as a string value, then run it by name with `tyrus run <name>`. For example, this entry makes `tyrus run example` execute `tyrus run example.tyr` from the project directory:

```json
{
  "scripts": {
    "example": "tyrus run example.tyr"
  }
}
```

Arguments for the configured command follow `--`, as in `tyrus run example -- --verbose`. `tyrus --init` preserves custom scripts while adding missing defaults; `tyrus --default` resets the manifest to generated project defaults and removes custom scripts.

## Documentation Site

The repository documentation lives in `docs/` and is built with VitePress:

<!-- @include: ../.fragments/docs/configuration-docs-commands.md -->

Current docs are published at `/`. Archived releases are generated from Git tags into paths such as `/v0.1.0/`. Version metadata lives in `docs/.vitepress/versions.ts`.
