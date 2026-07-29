```tyrus
interface Example {
    @cep()
    postalCode: string;
}

const valid: Example = { postalCode: "01310-100" };
```

```tyrus
const invalid: Example = { postalCode: "12345" }; // [!code error]
```

```text
error: value must be a valid Brazilian postal code
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { postalCode: "12345" }; // [!code error]
   |                            ^^^^^^^^^^^ @cep()
   |
   = note: validator-decorations-violation
```
