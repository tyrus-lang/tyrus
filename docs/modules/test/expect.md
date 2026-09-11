---
title: expect
description: Check a value with a matcher.
---

# expect

<SignatureBlock>expect&lt;T&gt;(value: T): Assertion</SignatureBlock>

`expect(value)` evaluates `value` exactly once and returns an assertion. A matcher called on the assertion compares the value and fails the test when the comparison does not hold. `.not` before the matcher inverts it.

| Matcher | Passes when |
| --- | --- |
| `toBe(expected)`, `toEqual(expected)`, `toStrictEqual(expected)` | the scalar value equals `expected` |
| `toBeTruthy()`, `toBeFalsy()` | the value is truthy or falsy |
| `toBeNull()`, `toBeUndefined()`, `toBeDefined()` | an optional value is absent or present |
| `toBeGreaterThan(n)`, `toBeGreaterThanOrEqual(n)` | the number is above `n` (or equal to it) |
| `toBeLessThan(n)`, `toBeLessThanOrEqual(n)` | the number is below `n` (or equal to it) |
| `toBeCloseTo(n)` | the float is within `0.005` of `n` |
| `toHaveLength(n)` | the string or array has length `n` |
| `toContain(text)`, `toMatch(text)` | the string contains `text` |
| `toThrow()`, `toThrow(message)` | calling the function throws (and the thrown `string` equals `message`); the function must declare `throws` and take no arguments |

A failed matcher names the values that were compared, with strings in quotes: `expected "abc" to equal "abd"`. `toBe`, `toEqual` and `toStrictEqual` compare scalar values; comparing objects and arrays is not supported yet and is reported when the program is compiled.

<!-- @include: ../../.fragments/modules/test/expect.md -->
