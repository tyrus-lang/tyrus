```tyrus
const digits: i32[] = [1, 2, 3, 2, 1];
const first: i64 = digits.indexOf(2);
// 1
```

::: danger error
```tyrus
const digits: i32[] = [1, 2, 3, 2, 1];
const first: i64 = digits.indexOf("2"); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:38
   |
 2 | const first: i64 = digits.indexOf("2");
   |                                    ^^ expected `i32`, found `string`
   |
help: pass an `i32` value to indexOf
```
:::
