```tyrus
let data: i32[] = [1, 2, 3, 4, 5];

data.copyWithin(0, 3);
// [4, 5, 3, 4, 5]
```

::: danger error
```tyrus
let data: i32[] = [1, 2, 3, 4, 5];
data.copyWithin("x", 3); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:3:21
   |
 3 | data.copyWithin("x", 3);
   |                 ^^^ expected `i64`, found `string`
   |
help: pass an integer index to copyWithin
```
:::
