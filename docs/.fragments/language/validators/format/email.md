```tyrus
interface Example {
    @email()
    contactEmail: string;
}

const valid: Example = { contactEmail: "user@example.com" };
```

```tyrus
const invalid: Example = { contactEmail: "not-an-email" }; // [!code error]
```

```text
error: value must be a valid e-mail address
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { contactEmail: "not-an-email" }; // [!code error]
   |                            ^^^^^^^^^^^^ @email()
   |
   = note: validator-decorations-violation
```
