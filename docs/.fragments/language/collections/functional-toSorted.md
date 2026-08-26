```tyrus
const original: i32[] = [42, 8, 15, 23, 4];
const sorted: i32[] = original.toSorted((left, right) => left - right);
// [4, 8, 15, 23, 42]
// original is unchanged
```

::: danger error
```tyrus
const original: i32[] = [42, 8, 15, 23, 4];
const sorted: i32[] = original.toSorted((left, right) => left > right); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:55
   |
 2 | const sorted: i32[] = original.toSorted((left, right) => left > right);
   |                                                            ^^^^^^^^^^^^ expected `i32`, found `boolean`
   |
help: the comparison function must return an `i32` (negative, zero, or positive)
```
:::
