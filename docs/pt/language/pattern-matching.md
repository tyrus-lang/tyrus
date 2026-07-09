---
title: Pattern Matching
description: Expressões match, arms com guard, wildcard, switch, narrowing de unions e exaustividade.
---

# Pattern Matching

`match` é uma forma nativa de fluxo de controle do rsts. Ela é intencionalmente diferente de TypeScript, que não tem sintaxe nativa de pattern matching.

## Match em Unions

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

Padrões suportados incluem matches de literal, wildcard `_`, bindings de captura, arms com guard e destructuring de objeto com match de campo literal. Padrões de array são parseados, mas atualmente rejeitados até que array-pattern codegen seja implementado.

## Exaustividade

Para subjects fechados como enum, boolean, literal union e tagged union, `match` deve cobrir toda variante ou incluir `_`. Arms inalcançáveis são reportados como warnings.

## Switch

```rsts
const name: string = "bob";

switch (name) {
    case "alice": { console.log("alice"); }
    case "bob": { console.log("bob"); }
    default: { console.log("unknown"); }
}
```

`switch` casa casos literais. `match` é preferido quando destructuring, narrowing ou exaustividade importa.
