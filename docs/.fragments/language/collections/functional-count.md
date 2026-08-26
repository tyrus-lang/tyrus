```tyrus
const numbers: i32[] = [1, 2, 3, 4, 5, 6];
console.log(numbers.count());               // 6
console.log(numbers.count(3));              // 1
console.log(numbers.count(value % 2 === 0)); // 3
console.log(numbers.count(value > 3));       // 3
```

::: danger error
```tyrus
const numbers: i32[] = [1, 2, 3, 4, 5, 6];
const total: i64 = numbers.count(value => value.toString()); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:49
   |
 2 | const total: i64 = numbers.count(value => value.toString());
   |                                           ^^^^^^^^^^^^^^^^ expected `boolean`, found `string`
   |
help: the count predicate must return a `boolean`
```
:::
