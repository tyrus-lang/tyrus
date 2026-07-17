---
title: Switch
description: Statements switch literales, defaults, diagnósticos de case duplicado y cuándo preferir match.
---

# Switch

`switch` es el statement de control de flujo familiar en estilo TypeScript-like para comparar un subject con cases literales.

```tyrus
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

```tyrus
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

Usa [`match`](./pattern-matching.md) cuando el branch necesita destructuring, guarded arms o narrowing sobre una tagged union. Usa `switch` para hacer dispatch sobre un enum o un valor literal.

```tyrus
enum PaymentStatus {
    Pending,
    Paid,
    Refused,
}

const status: PaymentStatus = PaymentStatus.Paid;

switch (status) {
    case PaymentStatus.Pending: {
        console.log("pending");
    }
    case PaymentStatus.Paid: {
        console.log("paid");
    }
    case PaymentStatus.Refused: {
        console.log("refused");
    }
}
```

::: warning Los patrones de match no son miembros de enum
Un patrón de `match` es un wildcard, un binding, un object pattern o un literal. Un miembro de enum como `PaymentStatus.Paid` no es un patrón, así que haz el dispatch sobre un enum con `switch` y reserva `match` para tagged unions y guarded arms.
:::
