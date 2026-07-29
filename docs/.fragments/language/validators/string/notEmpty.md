```tyrus
interface Example {
    @notEmpty()
    firstName: string;
}

const valid: Example = { firstName: "John" };
```

```tyrus
const invalid: Example = { firstName: "" }; // [!code error]
```

```text
error: value must not be empty
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { firstName: "" }; // [!code error]
   |                            ^^^^^^^^^ @notEmpty()
   |
   = note: validator-decorations-violation
```
