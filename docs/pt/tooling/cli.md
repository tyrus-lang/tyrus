---
title: CLI
description: Interface de linha de comando do rsts para scaffold, check, build, run, formatter, linter e integração com editor.
---

# CLI

A CLI `rsts` compila, executa, formata, analisa e cria scaffolds de projetos rsts.

## Criar um projeto

```bash
rsts new hello-rsts
cd hello-rsts
rsts run
```

Use `--target` quando você já sabe o formato do projeto.

```bash
rsts new service --target api
rsts new tool --target cli
rsts new script --target script
```

Execute `rsts new` sem informação suficiente para usar o fluxo interativo. A CLI pergunta o nome do projeto e o target, depois escreve a estrutura do projeto.

::: tip Projetos API
`rsts new --target api` cria estrutura orientada a API e defaults de lint para camadas route, controller, service e repository.
:::

## Comandos comuns

```bash
rsts check
rsts run
rsts build
rsts test
rsts fmt
rsts lint
rsts lsp
```

## Comandos de projeto

| Comando | Finalidade |
|---------|------------|
| `rsts new [name] [--target script|cli|api]` | Cria um novo projeto, de forma interativa quando faltam informações. |
| `rsts --init` | Adiciona chaves default ausentes em `rsts.json` preservando valores existentes. |
| `rsts info` | Imprime metadados do projeto. |
| `rsts check` | Faz parse, type-check e borrow-check sem gerar binário nativo. |
| `rsts build [--release] [--rotate-seal-key]` | Compila o projeto. |
| `rsts run [--release] [--rotate-seal-key]` | Compila e executa o projeto. |
| `rsts test [--release]` | Executa funções marcadas para o test harness. |

## Comandos de tooling

| Comando | Finalidade |
|---------|------------|
| `rsts fmt [--check] [--stdout] [--init] [--default] [<path>...]` | Formata arquivos fonte. |
| `rsts lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` | Reporta diagnósticos de lint. |
| `rsts lsp` | Inicia o Language Server por stdio. |

## Convenções de saída

Saída normal do programa pertence ao stdout. Saída de compilador, linter, falha de runtime, prompt e progresso pertence ao stderr para que programas gerados continuem amigáveis a pipes.

::: details Exemplo de CI
```bash
rsts check
rsts fmt --check
rsts lint --max-warnings 0
rsts test
```
:::
