```tyrus
const colors: string[] = ["red", "green", "blue"];
const updated: string[] = colors.with(1, "yellow");
// ["red", "yellow", "blue"]
// colors is unchanged
```

::: danger error
```tyrus
const colors: string[] = ["red", "green", "blue"];
const updated: string[] = colors.with(10, "yellow"); // [!code error]
```

```text
error[E0401]: index out of bounds
  --> src/main.tyr:2:40
   |
 2 | const updated: string[] = colors.with(10, "yellow");
   |                                        ^^ index 10 exceeds array length 3
   |
help: use a valid index within the array range
```
:::
