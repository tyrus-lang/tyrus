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
- Code generation atualmente rejeita construções async com um diagnóstico explícito até que o lowering async e a execução no runtime sejam implementados.

## Exemplo

```rsts
async function load(): Promise<i32> {
    return 42;
}
```

## Status de Runtime

Async e await são experimentais na documentação da v0.1.0. Eles são documentados aqui para que usuários entendam a direção da sintaxe, mas exemplos de produção não devem depender de lowering async nativo até que o trabalho de runtime esteja completo.
