```tyrus
interface Example {
    @nonNegative()
    balance: f64;
}

const valid: Example = { balance: 0.0 };
```

```tyrus
const invalid: Example = { balance: -1.0 }; // [!code error]
```

```text
error: value must be non-negative
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { balance: -1.0 }; // [!code error]
   |                            ^^^^^^^ @nonNegative()
   |
   = note: validator-decorations-violation
```
