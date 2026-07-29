```tyrus
interface Example {
    @multipleOf(5)
    quantity: i32;
}

const valid: Example = { quantity: 10 };
```

```tyrus
const invalid: Example = { quantity: 7 }; // [!code error]
```

```text
error: value must be a multiple of 5
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { quantity: 7 }; // [!code error]
   |                            ^^^^^^^^ @multipleOf(5)
   |
   = note: validator-decorations-violation
```
