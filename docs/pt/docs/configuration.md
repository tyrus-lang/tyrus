---
title: Configuração do Projeto
description: Estrutura do projeto, tyrus.json, scripts de documentação e fluxo de release.
---

# Configuração do Projeto

Um projeto tyrus gerado tem um manifesto pequeno, um ponto de entrada, arquivos de ambiente tipados opcionais e um diretório `target/` para artefatos gerados.

## Estrutura do Projeto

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

`src/main.tyr` é o arquivo de entrada obrigatório e deve declarar `const main = (): void => { ... };`. O caminho e a assinatura da função são fixos. `target/<name>.ll` é o LLVM IR gerado. `target/<name>` é o binário nativo compilado.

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

`project` descreve metadados do pacote. `build.optimize` seleciona o modo padrão de otimização. `security.envFile` habilita análise tipada de ambiente. `security.envSealed` troca o carregamento de ambiente em runtime por um artefato sealed criptografado.

## Site de Documentação

A documentação do repositório fica em `docs/` e é buildada com VitePress:

```bash
npm run docs:dev
npm run docs:build
npm run docs:build:versions
npm run docs:preview
```

A documentação atual é publicada em `/`. Releases arquivados são gerados a partir de Git tags em caminhos como `/v0.1.0/`. Metadados de versão ficam em `docs/.vitepress/versions.ts`.
