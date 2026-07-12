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
- O Language Server exibe hover nativo para `Promise<T>` e completions planejadas para métodos estáticos e de instância de Promise no estilo JavaScript.
- O codegen executa o primeiro recorte nativo: uma `async function main(): Promise<void>` sem parâmetros, `await` ou `return` explícito é transformada em frame pollable e executada pelo executor Tokio interno.
- Outras funções async, retornos async explícitos e o lowering de `await` ainda produzem erros explícitos de codegen não suportado, sem executar de forma síncrona silenciosa.

## Exemplo

<!-- @include: ../../.fragments/language/async-await/async-main.md -->

## Status de Runtime

Async e await continuam experimentais na v0.1.0. O runtime agora possui promises thread-safe, infraestrutura de suspensão dirigida por wake e executor Tokio, mas apenas o subconjunto de `async main` acima é executável. Código de produção não deve assumir que funções async gerais ou `await` funcionam até a conclusão das respectivas fases de lowering.
