---
title: Switch
description: Statements switch literais, defaults, diagnósticos de case duplicado e quando preferir match.
---

# Switch

`switch` é o statement de controle de fluxo familiar em estilo TypeScript-like para comparar um subject com cases literais.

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

::: tip Use switch para dispatch simples
Use `switch` quando o subject é um valor primitivo e cada branch é uma checagem de igualdade literal.
:::

## Cases duplicados

O linter reporta cases repetidos porque o segundo branch é inalcançável.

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

Use [`match`](./pattern-matching.md) quando o branch precisa de destructuring, guarded arms ou exaustividade sobre um conjunto fechado.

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

::: warning Exaustividade
`switch` não é a principal ferramenta de exaustividade. Prefira `match` para enums, unions literais, tagged unions e outros domínios fechados.
:::
