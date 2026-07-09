---
title: Project Configuration
description: Project structure, rsts.json, documentation scripts, and release workflow.
---

# Project Configuration

A generated rsts project has a small manifest, an entry point, optional typed environment files, and a `target/` directory for generated artifacts.

## Project Structure

```text
my-project/
├── rsts.json
├── .env
├── .env.example
├── .gitignore
├── src/
│   └── main.rsts
└── target/
    ├── my-project.ll
    └── my-project
```

`src/main.rsts` is the required entry point unless `build.entry` points somewhere else. `target/<name>.ll` is generated LLVM IR. `target/<name>` is the compiled native binary.

## rsts.json

```json
{
  "project": {
    "name": "my-project",
    "version": "0.1.0",
    "authors": ["Your Name"],
    "description": "My first rsts project"
  },
  "build": {
    "entry": "src/main.rsts",
    "optimize": false
  },
  "security": {
    "envFile": ".env",
    "envSealed": false
  },
  "dependencies": {}
}
```

`project` describes package metadata. `build.entry` selects the source file compiled by `rsts build` and `rsts run`. `security.envFile` enables typed environment analysis. `security.envSealed` switches runtime environment loading to an encrypted sealed artifact.

## Documentation Site

The repository documentation lives in `docs/` and is built with VitePress:

```bash
npm run docs:dev
npm run docs:build
npm run docs:build:versions
npm run docs:preview
```

Current docs are published at `/`. Archived releases are generated from Git tags into paths such as `/v0.1.0/`. Version metadata lives in `docs/.vitepress/versions.ts`.
