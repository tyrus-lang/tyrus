---
title: Project Configuration
description: Project structure, tyrus.json, documentation scripts, and release workflow.
---

# Project Configuration

A generated tyrus project has a small manifest, an entry point, optional typed environment files, and a `target/` directory for generated artifacts.

## Project Structure

```text
my-project/
├── tyrus.json
├── .env
├── .env.example
├── .gitignore
├── src/
│   └── main.tyr
└── target/
    ├── my-project.ll
    └── my-project
```

`src/main.tyr` is the required entry file and must declare `const main = (): void => { ... };`. The path and function signature are fixed. `target/<name>.ll` is generated LLVM IR. `target/<name>` is the compiled native binary.

## tyrus.json

```json
{
  "project": {
    "name": "my-project",
    "version": "0.1.0",
    "authors": ["Your Name"],
    "description": "My first tyrus project"
  },
  "build": {
    "optimize": false
  },
  "security": {
    "envFile": ".env",
    "envSealed": false
  },
  "dependencies": {}
}
```

`project` describes package metadata. `build.optimize` selects the default optimization mode. `security.envFile` enables typed environment analysis. `security.envSealed` switches runtime environment loading to an encrypted sealed artifact.

## Documentation Site

The repository documentation lives in `docs/` and is built with VitePress:

```bash
npm run docs:dev
npm run docs:build
npm run docs:build:versions
npm run docs:preview
```

Current docs are published at `/`. Archived releases are generated from Git tags into paths such as `/v0.1.0/`. Version metadata lives in `docs/.vitepress/versions.ts`.
