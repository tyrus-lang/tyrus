```tyrus
interface Example {
    @cnpj()
    companyTaxId: string;
}

const valid: Example = { companyTaxId: "11.444.777/0001-61" };
```

```tyrus
const invalid: Example = { companyTaxId: "12345678901234" }; // [!code error]
```

```text
error: value must be a valid Brazilian CNPJ
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { companyTaxId: "12345678901234" }; // [!code error]
   |                            ^^^^^^^^^^^^ @cnpj()
   |
   = note: validator-decorations-violation
```
