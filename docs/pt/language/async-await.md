---
title: Async e Await
description: Status atual em nível de linguagem de funções async, expressões await e Promise<T> em rsts.
---

# Async e Await

rsts suporta parsing e type checking para `async`, `await` e `Promise<T>`.

## Status

- `async function f(): Promise<T>` é aceito pelo parser e pelo checker.
- `await value` exige que `value` seja `Promise<T>` e produz `T`.
- `Promise` é reservado para o tipo nativo de resultado assíncrono; imports, aliases ou declarações de usuário chamadas `Promise` são rejeitados com `promise-native-shadow`.
- O Language Server oferece Quick Fixes para `return await` redundante e para adicionar `async` à função non-async que contém `await` quando a edição é determinística.
- O Language Server exibe hover nativo para `Promise<T>` e completions planejadas para métodos estáticos e de instância de Promise.
- A geração de código aceita funções assíncronas nomeadas sem parâmetros que retornam `Promise<void>`.
- Uma `async function main(): Promise<void>` sem parâmetros pode suspender e retomar em múltiplas expressões `await` no nível superior, com instruções comuns antes, entre e depois delas.
- Bindings locais antes de uma suspensão posterior são rejeitados até que valores locais possam ser armazenados no frame assíncrono.
- Funções assíncronas com parâmetros, payloads de Promise diferentes de void, pontos de suspensão aninhados, closures assíncronas e retornos assíncronos explícitos com valor ainda produzem erros de geração de código não suportado.

## Exemplo

<!-- @include: ../../.fragments/language/async-await/async-main.md -->

## Status de Runtime

Async e await continuam experimentais na v0.1.0. O subconjunto executável está limitado atualmente a funções `Promise<void>` sem parâmetros e pontos de suspensão no nível superior de `async main` sem bindings locais que atravessem uma suspensão posterior.
