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
  Finished — no errors
```
:::
