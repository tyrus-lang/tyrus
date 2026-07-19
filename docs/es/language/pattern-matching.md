---
title: Pattern Matching
description: Expresiones match, arms con guard, wildcard, narrowing de unions y exhaustividad.
---

# Pattern Matching

`match` es una forma nativa de flujo de control de tyrus. Es intencionalmente diferente de TypeScript, que no tiene sintaxis nativa de pattern matching.

## Match en Unions

```tyrus
type Result =
    | { tag: "success"; data: string }
    | { tag: "error"; code: i32; message: string };

const res: Result = { tag: "error", code: 404, message: "Not Found" };

match (res) {
    when ({ tag: "success", data }) => {
        console.log(`Data: ${data}`); // "Data: ..."
    }
    when ({ tag: "error", code, message }) if (code === 404) => {
        console.log(`Error specific 404: ${message}`); // "Error specific 404: Not Found"
    }
    when ({ tag: "error", message }) => {
        console.log(`Other error: ${message}`); // "Other error: ..."
    }
    _ => {
        console.log("Unknown result");
    }
}
```

Los patrones soportados incluyen matches de literal, wildcard `_`, bindings de captura, arms con guard y destructuring de objeto con match de campo literal. Los patrones de array se parsean, pero actualmente se rechazan hasta que array-pattern codegen sea implementado.

## Exhaustividad

Para subjects cerrados como enum, boolean, literal union y tagged union, `match` debe cubrir toda variante o incluir `_`. Arms inalcanzables se reportan como warnings.

::: tip Switch tiene una página dedicada
Usa [`switch`](./switch.md) para dispatch literal sobre valores primitivos. Usa `match` cuando importan destructuring, narrowing o exhaustividad.
:::
