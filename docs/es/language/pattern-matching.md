---
title: Pattern Matching
description: Expresiones match, arms con guard, wildcard, switch, narrowing de unions y exhaustividad.
---

# Pattern Matching

`match` es una forma nativa de flujo de control de rsts. Es intencionalmente diferente de TypeScript, que no tiene sintaxis nativa de pattern matching.

## Match en Unions

```rsts
type Result =
    | { tag: "success"; data: string }
    | { tag: "error"; code: i32; message: string };

const res: Result = { tag: "error", code: 404, message: "Not Found" };

match (res) {
    when ({ tag: "success", data }) => {
        console.log(`Data: ${data}`);
    }
    when ({ tag: "error", code, message }) if (code === 404) => {
        console.log(`Error specific 404: ${message}`);
    }
    when ({ tag: "error", message }) => {
        console.log(`Other error: ${message}`);
    }
    _ => {
        console.log("Unknown result");
    }
}
```

Los patrones soportados incluyen matches de literal, wildcard `_`, bindings de captura, arms con guard y destructuring de objeto con match de campo literal. Los patrones de array se parsean, pero actualmente se rechazan hasta que array-pattern codegen sea implementado.

## Exhaustividad

Para subjects cerrados como enum, boolean, literal union y tagged union, `match` debe cubrir toda variante o incluir `_`. Arms inalcanzables se reportan como warnings.

## Switch

```rsts
const name: string = "bob";

switch (name) {
    case "alice": { console.log("alice"); }
    case "bob": { console.log("bob"); }
    default: { console.log("unknown"); }
}
```

`switch` casa casos literales. `match` es preferido cuando destructuring, narrowing o exhaustividad importa.
