---
title: CLI
description: Visão geral da interface de linha de comando do rsts.
---

# CLI

A CLI `rsts` compila, executa, formata, analisa e cria scaffolds de projetos rsts.

## Comandos Comuns

```bash
rsts new app
rsts new app --target api
rsts check
rsts run
rsts build
rsts test
rsts fmt
rsts lint
rsts lsp
```

## Comandos de Projeto

- `rsts new [name] [--target script|cli|api]` cria um novo projeto.
- `rsts --init` adiciona chaves default ausentes em `rsts.json` preservando valores existentes.
- `rsts info` imprime metadados do projeto.
- `rsts check` faz parse, type-check e borrow-check sem gerar um binário nativo.
- `rsts build [--release] [--rotate-seal-key]` compila o projeto.
- `rsts run [--release] [--rotate-seal-key]` compila e executa o projeto.
- `rsts test [--release]` executa funções marcadas para o test harness.

## Comandos de Tooling

- `rsts fmt [--check] [--stdout] [--init] [--default] [<path>...]` formata arquivos fonte.
- `rsts lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` reporta diagnósticos de lint.
- `rsts lsp` inicia o Language Server por stdio.

## Convenções de Saída

Saída normal do programa pertence ao stdout. Saída de compilador, linter, falha de runtime, prompt e progresso pertence ao stderr para que programas gerados continuem amigáveis a pipes.
