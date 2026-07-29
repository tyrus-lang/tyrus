```tyrus
type T = Extract<"a" | "b" | "c", "a" | "b">;
const v: T = "a";
```

```tyrus
type T = Extract<"a" | "b" | "c", "a" | "b">;
const v: T = "c"; // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:16
   |
 2 | const v: T = "c";
   |              ^^^ expected `"a" | "b"`, found `"c"`
   |
help: `"c"` was not extracted from the union
```
