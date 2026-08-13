```tyrus
interface Example {
    @cpf()
    taxId: string;
}

const valid: Example = { taxId: "529.982.247-25" };
```

```tyrus
const invalid: Example = { taxId: "12345678901" }; // [!code error]
```

```text
error: value must be a valid Brazilian CPF
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { taxId: "12345678901" }; // [!code error]
   |                            ^^^^^^ @cpf()
   |
   = note: validator-decorations-violation
```
