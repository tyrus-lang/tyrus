```tyrus
const items: string[] = ["apple", "banana", "cherry"];
const index: i64 = items.findIndex(item => item === "banana");
// 1
```

::: danger error
```tyrus
const items: string[] = ["apple", "banana", "cherry"];
const index: i64 = items.findIndex(item => item.length); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:47
   |
 2 | const index: i64 = items.findIndex(item => item.length);
   |                                               ^^^^^^^^^^ expected `boolean`, found `i64`
   |
help: the findIndex predicate must return a `boolean`
```
:::
