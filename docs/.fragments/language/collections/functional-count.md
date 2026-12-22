```tyrus
const numbers: i32[] = [1, 2, 3, 4, 5, 6];
print(numbers.count());               // 6
print(numbers.count(3));              // 1
print(numbers.count(value % 2 === 0)); // 3
print(numbers.count(value > 3));       // 3
```

::: danger error
```tyrus
const numbers: i32[] = [1, 2, 3, 4, 5, 6];
const total: i64 = numbers.count(value => value.toString()); // [!code error]
```

```text
error[E0308]: type mismatch for `return`: expected `boolean`, found `string`
at /src/main.tyr:2:43
const total: i64 = numbers.count(value => value.toString());
                                          ^^^^^^^^^^^^^^^^
help: change the value or the annotation so their types match; convert numbers explicitly with `value as <type>`
```
:::
