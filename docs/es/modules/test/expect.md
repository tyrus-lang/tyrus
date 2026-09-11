---
title: expect
description: Comprueba un valor con un matcher.
---

# expect

<SignatureBlock>expect&lt;T&gt;(value: T): Assertion</SignatureBlock>

`expect(value)` evalúa `value` exactamente una vez y devuelve una aserción. Un matcher llamado sobre la aserción compara el valor y reprueba la prueba cuando la comparación no se cumple. `.not` antes del matcher lo invierte.

| Matcher | Pasa cuando |
| --- | --- |
| `toBe(expected)`, `toEqual(expected)`, `toStrictEqual(expected)` | los valores son iguales: un escalar, o un array de escalares comparado elemento a elemento |
| `toBeTruthy()`, `toBeFalsy()` | el valor es truthy o falsy |
| `toBeNull()`, `toBeUndefined()`, `toBeDefined()` | un valor opcional está ausente o presente |
| `toBeGreaterThan(n)`, `toBeGreaterThanOrEqual(n)` | el número es mayor que `n` (o igual a él) |
| `toBeLessThan(n)`, `toBeLessThanOrEqual(n)` | el número es menor que `n` (o igual a él) |
| `toBeCloseTo(n)` | el float está a lo sumo a `0.005` de `n` |
| `toHaveLength(n)` | la string o el array tiene longitud `n` |
| `toContain(text)`, `toMatch(text)` | la string contiene `text` |
| `toThrow()`, `toThrow(message)` | llamar a la función lanza (y la `string` lanzada es igual a `message`); la función debe declarar `throws` y no recibir argumentos |

Un matcher que falla nombra los valores comparados, con los strings entre comillas: `expected "abc" to equal "abd"`. `toBe`, `toEqual` y `toStrictEqual` comparan valores escalares, y arrays de ellos elemento a elemento, con la misma igualdad de elemento que usan `includes` e `indexOf`. Comparar objetos, o arrays de arrays, aún no es compatible y se informa al compilar el programa.

<!-- @include: ../../../.fragments/modules/test/expect.md -->
