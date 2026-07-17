---
title: Visão Geral da Sintaxe
description: Uma visão geral curta da sintaxe TypeScript-like usada pelo tyrus.
---

# Visão Geral da Sintaxe

tyrus mantém sintaxe familiar de TypeScript onde isso não enfraquece as garantias da linguagem. O parser aceita uma superfície com formato TypeScript, enquanto a análise semântica aplica checagens nativas de inicialização, nullability, ownership e fluxo de controle.

## Variáveis

```tyrus
const name: string = "tyrus";
let count: i32 = 1;
```

Bindings `const` são imutáveis depois da inicialização. Bindings `let` podem ser reatribuídos quando o novo valor é compatível com o tipo declarado.

## Funções

```tyrus
function add(left: i32, right: i32): i32 {
    return left + right;
}
```

Funções usam tipos explícitos para parâmetros e retorno. Uma função que não retorna `void` deve retornar um valor em todo caminho alcançável.

## Objetos

```tyrus
interface User {
    id: i32;
    name: string;
}
```

Interfaces descrevem formatos de objetos. Literais de objeto são checados estruturalmente contra os campos declarados.

## Módulos

```tyrus
import { readFileSync } from "tyrus:fs";
```

APIs nativas de runtime são importadas por nomes de módulo estáveis `tyrus:*` quando a superfície está implementada.

## Padrões de Segurança

- Variáveis devem ser inicializadas antes do uso.
- `null` é representado por tipos opcionais como `string?`.
- Valores non-Copy seguem regras de ownership e move.

## Diferenças Intencionais em Relação ao TypeScript

- tyrus não depende de Node.js nem do compilador TypeScript em runtime.
- APIs de runtime como filesystem, HTTP e futuros helpers com formato ECMAScript são recursos nativos do runtime.
- Valores opcionais usam a sintaxe familiar `T?`, `null`, `??` e narrowing em vez de expor diretamente `Option<T>` de Rust.
- Algumas sintaxes compatíveis com TypeScript são parseadas antes de terem lowering completo para código nativo; páginas experimentais apontam isso explicitamente.
