```tyrus
interface Example {
    @negative()
    debt: f64;
}

const valid: Example = { debt: -10.0 };
```

```tyrus
const invalid: Example = { debt: 10.0 }; // [!code error]
```

```text
error: value must be negative
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { debt: 10.0 }; // [!code error]
   |                            ^^^^ @negative()
   |
   = note: validator-decorations-violation
```
