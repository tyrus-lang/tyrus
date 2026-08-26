```tyrus
const items: i32[] = [10, 20, 30];
for (const value of items.values()) {
    console.log(value); // 10, 20, 30
}
```

::: danger error
```tyrus
const items: i32[] = [10, 20, 30];
const vals: i32[] = items.values(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:16
   |
 2 | const vals: i32[] = items.values();
   |                      ^^^^^^^^^^^^^ expected `i32[]`, found iterable of `i32`
   |
help: use `for...of` to iterate over values
```
:::
