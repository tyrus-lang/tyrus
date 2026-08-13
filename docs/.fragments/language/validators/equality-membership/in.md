```tyrus
interface Example {
    @in(["red", "green", "blue"])
    color: string;
}

const valid: Example = { color: "blue" };
```

```tyrus
const invalid: Example = { color: "yellow" }; // [!code error]
```

```text
error: value must be one of ["red", "green", "blue"]
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { color: "yellow" }; // [!code error]
   |                            ^^^^^ @in(["red", "green", "blue"])
   |
   = note: validator-decorations-violation
```
