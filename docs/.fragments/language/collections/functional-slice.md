```tyrus
const letters: string[] = ["a", "b", "c", "d", "e"];
const middle: string[] = letters.slice(1, 4);
// ["b", "c", "d"]
```

::: danger error
```tyrus
const letters: string[] = ["a", "b", "c", "d", "e"];
const middle: i32[] = letters.slice(1, 4); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:16
   |
 2 | const middle: i32[] = letters.slice(1, 4);
   |                                     ^^^^ expected `string`, found `i32`
   |
help: change the annotation to `string[]`
```
:::
