---
title: Exemplos da API de Runtime
description: Exemplos práticos de tyrus com interfaces, validators, pattern matching, pipelines e módulos nativos.
---

# Exemplos da API de Runtime

Estes exemplos mostram o estilo esperado em programas tyrus: sintaxe TypeScript-like, tipos explícitos quando ajudam a leitura, módulos de runtime nativos e semântica de segurança baseada em Rust.

## Interface e validators

<!-- @include: ../.fragments/api-examples/interface-and-validators.md -->

Validator decorations são checadas em tempo de compilação para valores literais e em runtime para valores dinâmicos.

## Pattern matching

<!-- @include: ../.fragments/api-examples/pattern-matching.md -->

`match` sobre conjuntos fechados é verificado por exaustividade.

## Operador pipeline

<!-- @include: ../.fragments/api-examples/pipeline-operator.md -->

O placeholder `%` marca onde o valor do pipeline é passado para a próxima chamada.

## Módulo de arquivos

<!-- @include: ../.fragments/api-examples/file-module.md -->

`tyrus:fs` é implementado pelo runtime nativo, não por Node.js.

## Controller HTTP

<!-- @include: ../.fragments/api-examples/http-controller.md -->

Regras de lint para API preferem `HttpStatus`, exigem que caminhos de sucesso do controller enviem resposta e mantêm camadas route, controller, service e repository separadas.

## Helpers CLI

<!-- @include: ../.fragments/api-examples/cli-helpers.md -->

UI chrome de terminal vai para stderr para manter stdout útil para saída de dados.
