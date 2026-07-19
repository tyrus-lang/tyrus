---
title: Flujo de control
description: Condicionales, loops, switch, match, return, throw y try/catch/finally en tyrus.
---

# Flujo de control

tyrus soporta formas familiares de statements para branches, loops y salidas anticipadas. La sintaxis es TypeScript-like, mientras el checker valida inicialización, ownership y caminos de retorno.

## Condicionales

```tyrus
if (enabled) {
    console.log("enabled");
} else if (fallback) {
    console.log("fallback");
} else {
    console.log("disabled");
}
```

La condición es un `boolean`, o un `T?` usado como test de presencia: un opcional es verdadero cuando tiene valor. Lo mismo aplica a `while`, `for`, el ternario `? :`, `&&`, `||` y `!`. En la rama donde el opcional se sabe presente — el cuerpo de un `if`, el lado verdadero de un ternario o el lado derecho de un `&&` — se estrecha a su tipo no-opcional.

## Condiciones y statements de cortocircuito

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

`cond && effect();` y `cond || effect();` también son statements válidos: ejecutan el lado derecho por su efecto de cortocircuito, así que el lado derecho puede retornar `void`.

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

`do...while` ejecuta el cuerpo al menos una vez.

## for clásico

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

Usa `for...of` para arrays y valores iterables de runtime. El binding puede desestructurar cada elemento con un patrón de array/tupla `[left, right]` o de objeto `{ x, y }`, lo que combina bien con las entries `[clave, valor]` de un `Map`.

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

`for...in` itera sobre los nombres de los campos de un objeto. Un array no es un tipo objeto, así que usa `keys()` con `for...of` cuando el índice es el valor que necesitas; los índices de array son `usize` en la API nativa de colecciones.

```tyrus
const labels: string[] = ["zero", "one"];

for (const index of labels.keys()) {
    console.log(index); // 0, 1
}
```

## break y continue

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

`break` sale del loop o `switch` envolvente más cercano. `continue` avanza el loop envolvente más cercano y también funciona dentro de un `switch` o `match` anidado. Un arm de `match` nunca tiene fallthrough y rechaza un `break` que podría alcanzar una estructura de control externa (`E0269`). Un `break` fuera de todo loop y `switch`, o un `continue` fuera de todo loop, es un error (`E0268`).

## return

```tyrus
function label(enabled: boolean): string {
    if (enabled) {
        return "enabled";
    }

    return "disabled";
}
```

El checker rechaza funciones con retorno non-`void` que pueden terminar sin devolver un valor.

## switch y match

Usa [`switch`](./switch.md) para dispatch literal sobre valores primitivos. Usa [`match`](./pattern-matching.md) para destructuring, narrowing y exhaustividad sobre dominios cerrados.

## throw y try/catch/finally

```tyrus
try {
    run();
} catch (error: string) {
    console.error(error);
} finally {
    cleanup();
}
```

El bloque `finally` se ejecuta antes de que el control salga de `try` o `catch`, incluso por `return`, `throw`, `break` o `continue`.

::: warning Evita flujo inseguro en finally
Retornar, lanzar, dar break o continue en `finally` puede sobrescribir el flujo original y es reportado por reglas de lint.
:::
