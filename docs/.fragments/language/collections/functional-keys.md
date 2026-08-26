```tyrus
const items: string[] = ["x", "y", "z"];
for (const index of items.keys()) {
    console.log(index); // 0, 1, 2
}
```

::: danger error
```tyrus
const items: string[] = ["x", "y", "z"];
const keys: i64[] = items.keys(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:15
   |
 2 | const keys: i64[] = items.keys();
   |                      ^^^^^^^^^^^ expected `i64[]`, found iterable of `i64`
   |
help: use `for...of` to iterate over keys
```
:::
