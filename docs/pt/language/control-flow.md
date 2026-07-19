---
title: Fluxo de controle
description: Condicionais, loops, switch, match, return, throw e try/catch/finally em tyrus.
---

# Fluxo de controle

tyrus suporta formas familiares de statements para branches, loops e saídas antecipadas. A sintaxe é TypeScript-like, enquanto o checker valida inicialização, ownership e caminhos de retorno.

## Condicionais

```tyrus
if (enabled) {
    console.log("enabled");
} else if (fallback) {
    console.log("fallback");
} else {
    console.log("disabled");
}
```

A condição é um `boolean`, ou um `T?` usado como teste de presença: um opcional é verdadeiro quando tem valor. O mesmo vale para `while`, `for`, o ternário `? :`, `&&`, `||` e `!`. No ramo em que o opcional é sabidamente presente — o corpo de um `if`, o lado verdadeiro de um ternário ou o lado direito de um `&&` — ele é estreitado para o tipo não-opcional.

## Condições e statements de curto-circuito

```tyrus
const user: User? = find();

// Ternary and `&&` narrow the optional to its present type in the truthy branch.
const label: string = user ? user.name : "anonymous";
const isAda: boolean = user && user.name === "Ada";

// A logical expression statement runs the right side for its side effect.
const enabled: boolean = ready();
enabled && notify();
invalid() || abort();
```

`cond && effect();` e `cond || effect();` também são statements válidos: rodam o lado direito pelo efeito de curto-circuito, então o lado direito pode retornar `void`.

## while

```tyrus
let index: u32 = 0;

while (index < 3) {
    console.log(index); // 0, 1, 2
    index += 1;
}
```

## do...while

```tyrus
let attempts: u32 = 0;

do {
    attempts += 1;
    console.log(attempts); // 1, 2, 3
} while (attempts < 3);
```

`do...while` executa o corpo pelo menos uma vez.

## for clássico

```tyrus
for (let index: u32 = 0; index < 3; index += 1) {
    console.log(index); // 0, 1, 2
}
```

## for...of

```tyrus
const names: string[] = ["Ada", "Grace", "Linus"];

for (const name of names) {
    console.log(name); // "Ada", "Grace", "Linus"
}
```

Use `for...of` para arrays e valores iteráveis de runtime. O binding pode desestruturar cada elemento com um padrão de array/tupla `[left, right]` ou de objeto `{ x, y }`, o que combina bem com as entries `[chave, valor]` de um `Map`.

```tyrus
const pairs: [i32, i32][] = [[1, 2], [3, 4]];
for (const [left, right] of pairs) {
    console.log(left + right); // 3, 7
}

const scores = new Map<string, i32>();
scores.set("ada", 1);
for (const [name, score] of scores.entries()) {
    console.log(name, score); // "ada" 1
}
```


## for...in

```tyrus
interface Config {
    host: string;
    port: i32;
}

const config: Config = { host: "localhost", port: 8080 };

for (const key in config) {
    console.log(key); // "host", "port"
}
```

`for...in` itera sobre os nomes dos campos de um objeto. Um array não é um tipo objeto, então use `keys()` com `for...of` quando o índice é o valor que você precisa; índices de array são `usize` na API nativa de coleções.

```tyrus
const labels: string[] = ["zero", "one"];

for (const index of labels.keys()) {
    console.log(index); // 0, 1
}
```

## break e continue

```tyrus
for (let index: u32 = 0; index < 10; index += 1) {
    if (index === 2) {
        continue;
    }

    if (index === 5) {
        break;
    }

    console.log(index); // 0, 1, 3, 4
}
```

`break` sai do loop ou `switch` envolvente mais próximo. `continue` avança o loop envolvente mais próximo e também funciona dentro de um `switch` ou `match` aninhado. Um arm de `match` nunca tem fallthrough e rejeita um `break` que poderia atingir uma estrutura de controle externa (`E0269`). Um `break` fora de todo loop e `switch`, ou um `continue` fora de todo loop, é um erro (`E0268`).

## return

```tyrus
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

```tyrus
try {
    run();
} catch (error: string) {
    console.error(error);
} finally {
    cleanup();
}
```

O bloco `finally` executa antes de o controle sair de `try` ou `catch`, inclusive por `return`, `throw`, `break` ou `continue`.

::: warning Evite fluxo inseguro em finally
Retornar, lançar, dar break ou continue em `finally` pode sobrescrever o fluxo original e é reportado por regras de lint.
:::
