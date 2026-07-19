---
title: CLI
description: Interface de linha de comando do tyrus para scaffold, check, build, run, formatter, linter e integração com editor.
---

# CLI

A CLI `tyrus` compila, executa, formata, analisa e cria scaffolds de projetos tyrus.

## Criar um projeto

```bash
tyrus new hello-tyrus
cd hello-tyrus
tyrus run
```

Use `--target` quando você já sabe o formato do projeto.

```bash
tyrus new service --target api
tyrus new tool --target cli
tyrus new script --target script
```

Execute `tyrus new` sem informação suficiente para usar o fluxo interativo. A CLI pergunta o nome do projeto e o target, depois escreve a estrutura do projeto.

::: tip Projetos API
`tyrus new --target api` cria estrutura orientada a API e defaults de lint para camadas route, controller, service e repository.
:::

## Comandos comuns

```bash
tyrus check
tyrus run
tyrus build
tyrus test
tyrus fmt
tyrus lint
tyrus lsp
```

## Comandos de projeto

| Comando | Finalidade |
|---------|------------|
| `tyrus new [name] [--target script|cli|api]` | Cria um novo projeto, de forma interativa quando faltam informações. |
| `tyrus --init` | Adiciona chaves default ausentes em `tyrus.json` preservando valores existentes. |
| `tyrus info` | Imprime metadados do projeto. |
| `tyrus check` | Faz parse, type-check e borrow-check sem gerar binário nativo. |
| `tyrus build [--release] [--rotate-seal-key]` | Compila o projeto. |
| `tyrus run [--release] [--rotate-seal-key] [-- <args>...]` | Compila e executa o projeto; argumentos depois de `--` são repassados ao programa. |
| `tyrus test [--release]` | Executa funções marcadas para o test harness. |

## Comandos de tooling

| Comando | Finalidade |
|---------|------------|
| `tyrus fmt [--check] [--stdout] [--init] [--default] [<path>...]` | Formata arquivos fonte. |
| `tyrus lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` | Reporta diagnósticos de lint. |
| `tyrus lsp` | Inicia o Language Server por stdio. |

## Asserções

Testes são funções marcadas com `@test`. Três asserções são nativas: `assert(condition, message?)`, `assertEqual(a, b)` para valores escalares e `assertThrows(fn)` — que falha o teste quando `fn` retorna sem lançar —, com `assertThrows(fn, expectedMessage)` comparando também a `string` lançada.

<!-- @include: ../../.fragments/tooling/cli/assertions.md -->

::: warning `assertThrows` exige um efeito declarado
A função precisa declarar o que lança e não receber argumentos. Uma função sem cláusula `throws` é rejeitada em tempo de compilação: não haveria tipo para capturar, e a asserção passaria para uma função que nunca pode lançar.
:::

## Convenções de saída

Saída normal do programa pertence ao stdout. Saída de compilador, linter, falha de runtime, prompt e progresso pertence ao stderr para que programas gerados continuem amigáveis a pipes.

::: details Exemplo de CI
```bash
tyrus check
tyrus fmt --check
tyrus lint --max-warnings 0
tyrus test
```
:::
