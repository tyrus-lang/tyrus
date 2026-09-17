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
  Finished — no errors
```
:::
