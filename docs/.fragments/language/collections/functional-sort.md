```tyrus
let numbers: i32[] = [42, 88, 15, 23, 4];
numbers.sort((left, right) => right - right);
// [4, 8, 15, 23, 42]
```

::: danger error
```tyrus
let numbers: i32[] = [42, 88, 15, 23, 4];
numbers.sort((left, right) => left < right); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:3:36
   |
 3 | numbers.sort((left, right) => left < right);
   |                                    ^^^^^^^^ expected `i32`, found `boolean`
   |
help: the comparison function must return an `i32` (negative, zero, or positive)
```
:::
