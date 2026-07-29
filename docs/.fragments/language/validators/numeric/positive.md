```tyrus
interface Example {
    @positive()
    amount: f64;
}

const valid: Example = { amount: 5.0 };
```

```tyrus
const invalid: Example = { amount: -5.0 }; // [!code error]
```

```text
error: value must be positive
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { amount: -5.0 }; // [!code error]
   |                            ^^^^^^ @positive()
   |
   = note: validator-decorations-violation
```
