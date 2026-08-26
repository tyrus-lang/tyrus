```tyrus
const letters: string[] = ["a", "b", "c", "d", "e"];
const parts: [string[], string[]] = letters.splitAt(2);
// [["a", "b"], ["c", "d", "e"]]
```

::: danger error
```tyrus
const letters: string[] = ["a", "b"];
const parts: [string[], string[]] = letters.splitAt(10); // [!code error]
```

```text
error[E0401]: index out of bounds
  --> src/main.tyr:2:56
   |
 2 | const parts: [string[], string[]] = letters.splitAt(10);
   |                                                        ^^ index 10 exceeds array length 2
   |
help: use an index between 0 and the array length
```
:::
