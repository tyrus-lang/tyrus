---
title: Fluxo de controle
description: Condicionais, loops, switch, match, return, throw e try/catch/finally em rsts.
---

# Fluxo de controle

rsts suporta formas familiares de statements para branches, loops e saídas antecipadas. A sintaxe é TypeScript-like, enquanto o checker valida inicialização, ownership e caminhos de retorno.

## Condicionais

```rsts
if (enabled) {
    console.log("enabled");
} else if (fallback) {
    console.log("fallback");
} else {
    console.log("disabled");
}
```

A condição deve ser `boolean`.

## while

```rsts
let index: u32 = 0;

while (index < 3) {
    console.log(index);
    index += 1;
}
```

## do...while

```rsts
let attempts: u32 = 0;

do {
    attempts += 1;
    console.log(attempts);
} while (attempts < 3);
```

`do...while` executa o corpo pelo menos uma vez.

## for clássico

```rsts
for (let index: u32 = 0; index < 3; index += 1) {
    console.log(index);
}
```

## for...of

```rsts
const names: string[] = ["Ada", "Grace", "Linus"];

for (const name of names) {
    console.log(name);
}
```

Use `for...of` para arrays e valores iteráveis de runtime.

## for...in

```rsts
const labels: string[] = ["zero", "one"];

for (const index in labels) {
    console.log(index);
}
```

Use `for...in` quando o índice/chave é o valor que você precisa. Para arrays, índices usam `usize` na API nativa de coleções.

## break e continue

```rsts
for (let index: u32 = 0; index < 10; index += 1) {
    if (index === 2) {
        continue;
    }

    if (index === 5) {
        break;
    }

    console.log(index);
}
```

## return

```rsts
function label(enabled: boolean): string {
    if (enabled) {
        return "enabled";
    }

    return "disabled";
}
```

O checker rejeita funções com retorno non-`void` que podem terminar sem retornar valor.

## switch e match

Use [`switch`](./switch.md) para dispatch literal sobre valores primitivos. Use [`match`](./pattern-matching.md) para destructuring, narrowing e exaustividade sobre domínios fechados.

## throw e try/catch/finally

```rsts
try {
    run();
} catch (error) {
    console.error(error);
} finally {
    cleanup();
}
```

::: warning Evite fluxo inseguro em finally
Retornar, lançar, dar break ou continue em `finally` pode sobrescrever o fluxo original e é reportado por regras de lint.
:::
