---
title: Configuração do Projeto
description: Estrutura do projeto, rsts.json, scripts de documentação e fluxo de release.
---

# Configuração do Projeto

Um projeto rsts gerado tem um manifesto pequeno, um ponto de entrada, arquivos de ambiente tipados opcionais e um diretório `target/` para artefatos gerados.

## Estrutura do Projeto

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

`src/main.rsts` é o ponto de entrada obrigatório, a menos que `build.entry` aponte para outro arquivo. `target/<name>.ll` é o LLVM IR gerado. `target/<name>` é o binário nativo compilado.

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

`project` descreve metadados do pacote. `build.entry` escolhe o arquivo fonte compilado por `rsts build` e `rsts run`. `security.envFile` habilita análise tipada de ambiente. `security.envSealed` troca o carregamento de ambiente em runtime por um artefato sealed criptografado.

## Site de Documentação

A documentação do repositório fica em `docs/` e é buildada com VitePress:

```bash
npm run docs:dev
npm run docs:build
npm run docs:build:versions
npm run docs:preview
```

A documentação atual é publicada em `/`. Releases arquivados são gerados a partir de Git tags em caminhos como `/v0.1.0/`. Metadados de versão ficam em `docs/.vitepress/versions.ts`.
