```tyrus
interface Example {
    @isUppercase()
    countryCode: string;
}

const valid: Example = { countryCode: "BR" };
```

```tyrus
const invalid: Example = { countryCode: "br" }; // [!code error]
```

```text
error: value must already be uppercase
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { countryCode: "br" }; // [!code error]
   |                            ^^^^^^^^^^^ @isUppercase()
   |
   = note: validator-decorations-violation
```
