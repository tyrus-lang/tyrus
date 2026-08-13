```tyrus
interface Example {
    @integer()
    count: f64;
}

const valid: Example = { count: 42.0 };
```

```tyrus
const invalid: Example = { count: 3.14 }; // [!code error]
```

```text
error: value must be an integer
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { count: 3.14 }; // [!code error]
   |                            ^^^^^ @integer()
   |
   = note: validator-decorations-violation
```
