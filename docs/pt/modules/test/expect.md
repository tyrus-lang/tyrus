---
title: expect
description: Verifica um valor com um matcher.
---

# expect

<SignatureBlock>expect&lt;T&gt;(value: T): Assertion</SignatureBlock>

`expect(value)` avalia `value` exatamente uma vez e retorna uma asserção. Um matcher chamado sobre a asserção compara o valor e reprova o teste quando a comparação não se sustenta. `.not` antes do matcher o inverte.

| Matcher | Passa quando |
| --- | --- |
| `toBe(expected)`, `toEqual(expected)`, `toStrictEqual(expected)` | os valores são iguais: um escalar, um array de escalares elemento a elemento, ou um objeto campo a campo |
| `toBeTruthy()`, `toBeFalsy()` | o valor é truthy ou falsy |
| `toBeNull()`, `toBeUndefined()`, `toBeDefined()` | um valor opcional está ausente ou presente |
| `toBeGreaterThan(n)`, `toBeGreaterThanOrEqual(n)` | o número é maior que `n` (ou igual a ele) |
| `toBeLessThan(n)`, `toBeLessThanOrEqual(n)` | o número é menor que `n` (ou igual a ele) |
| `toBeCloseTo(n)` | o float está a no máximo `0.005` de `n` |
| `toHaveLength(n)` | a string ou o array tem comprimento `n` |
| `toContain(value)` | a string contém a substring, ou o array contém o elemento |
| `toMatch(text)` | a string contém `text` |
| `toThrow()`, `toThrow(message)` | chamar a função lança (e a `string` lançada é igual a `message`); a função precisa declarar `throws` e não receber argumentos |

Um matcher que falha cita os valores comparados, com strings entre aspas: `expected "abc" to equal "abd"`. `toBe`, `toEqual` e `toStrictEqual` comparam valores escalares, arrays deles elemento a elemento (com a mesma igualdade de elemento que `includes` e `indexOf` usam) e objetos campo a campo (a mesma comparação que o `equals` automático faz). Arrays de arrays, e arrays de objetos, ainda não são suportados e são reportados quando o programa é compilado.

<!-- @include: ../../../.fragments/modules/test/expect.md -->
