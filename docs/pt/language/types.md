---
title: Tipos
description: Visão geral de tipos primitivos, opcionais, objeto, array, tupla, union e função em rsts.
---

# Tipos

rsts usa anotações de tipo com formato TypeScript e semântica nativa aplicada pelo compilador.

## Tipos Primitivos

Primitivos comuns incluem `i32`, `i64`, `f32`, `f64`, `boolean`, `string`, `void`, `unknown` e `never`.

```rsts
const answer: i32 = 42;
const enabled: boolean = true;
const label: string = "rsts";
```

## Tipos Opcionais

```rsts
const name: string? = getName();
const label: string = name ?? "anonymous";
```

Valores opcionais devem ser checados, narrowed ou tratados explicitamente antes do uso.

## Tipos de Objeto

```rsts
interface Account {
    id: i32;
    email: string;
}
```

Literais de objeto são checados estruturalmente contra declarações de interface.

## Arrays e Tuplas

Arrays e tuplas usam anotações com formato TypeScript e checagens nativas.

```rsts
const scores: i32[] = [10, 20, 30];
const point: [i32, i32] = [10, 20];
```

## Tipos de Função

Assinaturas de função incluem tipos de parâmetros e retorno.

```rsts
function double(value: i32): i32 {
    return value * 2;
}
```

## Status

O type checker é a fonte de verdade tanto para diagnósticos da CLI quanto para diagnósticos do Language Server. Alguns padrões avançados de TypeScript podem ser parseados antes de terem code generation nativo completo.
