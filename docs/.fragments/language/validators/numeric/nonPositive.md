```tyrus
interface Example {
    @nonPositive()
    withdrawal: f64;
}

const valid: Example = { withdrawal: 0.0 };
```

```tyrus
const invalid: Example = { withdrawal: 5.0 }; // [!code error]
```

```text
error: value must be non-positive
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { withdrawal: 5.0 }; // [!code error]
   |                            ^^^^^^^^^^ @nonPositive()
   |
   = note: validator-decorations-violation
```
