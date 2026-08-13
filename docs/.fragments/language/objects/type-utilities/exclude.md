```tyrus
type T = Exclude<"a" | "b" | "c", "a">;
const v: T = "b";
```

```tyrus
type T = Exclude<"a" | "b" | "c", "a">;
const v: T = "a"; // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:16
   |
 2 | const v: T = "a";
   |              ^^^ expected `"b" | "c"`, found `"a"`
   |
help: `"a"` was excluded from the union
```
