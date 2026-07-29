```tyrus
interface Example {
    @maxLength(50)
    displayName: string;
}

const valid: Example = { displayName: "A".repeat(10) };
```

```tyrus
const invalid: Example = { displayName: "A".repeat(51) }; // [!code error]
```

```text
error: value must contain at most 50 characters
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { displayName: "A".repeat(51) }; // [!code error]
   |                            ^^^^^^^^^^^ @maxLength(50)
   |
   = note: validator-decorations-violation
```
