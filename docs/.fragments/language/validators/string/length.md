```tyrus
interface Example {
    @length(8)
    code: string;
}

const valid: Example = { code: "12345678" };
```

```tyrus
const invalid: Example = { code: "1234567" }; // [!code error]
```

```text
error: value must have exactly 8 characters
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { code: "1234567" }; // [!code error]
   |                            ^^^^ @length(8)
   |
   = note: validator-decorations-violation
```
