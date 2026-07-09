---
title: Switch
description: Statements switch literales, defaults, diagnósticos de case duplicado y cuándo preferir match.
---

# Switch

`switch` es el statement de control de flujo familiar en estilo TypeScript-like para comparar un subject con cases literales.

```rsts
const role: string = "admin";

switch (role) {
    case "admin": {
        console.log("full access");
    }
    case "operator": {
        console.log("limited access");
    }
    default: {
        console.log("read-only access");
    }
}
```

::: tip Usa switch para dispatch simple
Usa `switch` cuando el subject es un valor primitivo y cada branch es una comprobación de igualdad literal.
:::

## Cases duplicados

El linter reporta cases repetidos porque el segundo branch es inalcanzable.

```rsts
switch (role) {
    case "admin": {
        console.log("first");
    }
    case "admin": { // [!code error]
        console.log("duplicate");
    }
}
```

## Switch vs Match

Usa [`match`](./pattern-matching.md) cuando el branch necesita destructuring, guarded arms o exhaustividad sobre un conjunto cerrado.

```rsts
enum PaymentStatus {
    Pending,
    Paid,
    Refused,
}

match (status) {
    when (PaymentStatus.Pending) => console.log("pending");
    when (PaymentStatus.Paid) => console.log("paid");
    when (PaymentStatus.Refused) => console.log("refused");
}
```

::: warning Exhaustividad
`switch` no es la principal herramienta de exhaustividad. Prefiere `match` para enums, unions literales, tagged unions y otros dominios cerrados.
:::
