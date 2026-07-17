---
title: Vista General de la Sintaxis
description: Una vista general corta de la sintaxis TypeScript-like usada por tyrus.
---

# Vista General de la Sintaxis

tyrus mantiene sintaxis familiar de TypeScript cuando eso no debilita las garantías del lenguaje. El parser acepta una superficie con forma de TypeScript, mientras el análisis semántico aplica comprobaciones nativas de inicialización, nullability, ownership y flujo de control.

## Variables

```tyrus
const name: string = "tyrus";
let count: i32 = 1;
```

Los bindings `const` son inmutables después de la inicialización. Los bindings `let` pueden reasignarse cuando el nuevo valor es compatible con el tipo declarado.

## Funciones

```tyrus
function add(left: i32, right: i32): i32 {
    return left + right;
}
```

Las funciones usan tipos explícitos para parámetros y retorno. Una función que no retorna `void` debe retornar un valor en todo camino alcanzable.

## Objetos

```tyrus
interface User {
    id: i32;
    name: string;
}
```

Las interfaces describen formas de objetos. Los literales de objeto se comprueban estructuralmente contra los campos declarados.

## Módulos

```tyrus
import { readFileSync } from "tyrus:fs";
```

Las APIs nativas de runtime se importan por nombres de módulo estables `tyrus:*` cuando la superficie está implementada.

## Valores Predeterminados de Seguridad

- Las variables deben inicializarse antes del uso.
- `null` se representa mediante tipos opcionales como `string?`.
- Los valores non-Copy siguen reglas de ownership y move.

## Diferencias Intencionales con TypeScript

- tyrus no depende de Node.js ni del compilador TypeScript en runtime.
- APIs de runtime como filesystem, HTTP y futuros helpers con forma ECMAScript son recursos nativos del runtime.
- Los valores opcionales usan la sintaxis familiar `T?`, `null`, `??` y narrowing en vez de exponer directamente `Option<T>` de Rust.
- Algunas sintaxis compatibles con TypeScript se parsean antes de tener lowering completo a código nativo; las páginas experimentales lo indican explícitamente.
