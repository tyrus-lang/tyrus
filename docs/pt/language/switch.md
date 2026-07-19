---
title: Switch
description: Statements switch literais, defaults, diagnósticos de case duplicado e quando preferir match.
---

# Switch

`switch` é o statement de controle de fluxo familiar em estilo TypeScript-like para comparar um subject com cases literais.

```tyrus
const role: string = "admin";

switch (role) {
    case "admin": {
        console.log("full access");
        break;
    }
    case "operator": {
        console.log("limited access");
        break;
    }
    default: {
        console.log("read-only access");
    }
}
```

::: tip Use switch para dispatch simples
Use `switch` quando o subject é um valor primitivo e cada branch é uma checagem de igualdade literal.
:::

## Fallthrough e break

Como no TypeScript, a execução continua do case correspondente para cada body seguinte. Use `break` para sair do `switch` (ou loop) mais próximo. Omiti-lo é útil quando vários cases compartilham comportamento:

```tyrus
switch (role) {
    case "admin": {
        console.log("privileged");
    }
    case "operator": {
        console.log("authenticated");
        break;
    }
    default: {
        console.log("anonymous");
    }
}
```

Com `"admin"`, isso imprime `privileged` e `authenticated`. Um `continue` dentro de um `switch` ainda avança o loop envolvente mais próximo. Diferentemente de `switch`, [`match`](./pattern-matching.md) nunca tem fallthrough.

## Cases duplicados

O linter reporta cases repetidos porque o segundo branch é inalcançável.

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

```text
error[E0003]: duplicate match case
  --> src/main.tyr:4:10
   |
 2 |     case "admin": {
   |          ^^^^^^^ first use here
 4 |     case "admin": { // [!code error]
   |          ^^^^^^^ duplicate case
   |
help: remove the duplicate case or use a different value
```

## Switch vs Match

Use [`match`](./pattern-matching.md) quando o branch precisa de destructuring, guarded arms ou narrowing sobre uma tagged union. Use `switch` para fazer dispatch sobre um enum ou um valor literal.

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
        break;
    }
    case PaymentStatus.Paid: {
        console.log("paid");
        break;
    }
    case PaymentStatus.Refused: {
        console.log("refused");
        break;
    }
}
```

::: warning Padrões de match não são membros de enum
Um padrão de `match` é um wildcard, um binding, um object pattern ou um literal. Um membro de enum como `PaymentStatus.Paid` não é um padrão, então faça o dispatch sobre um enum com `switch` e reserve o `match` para tagged unions e guarded arms.
:::
