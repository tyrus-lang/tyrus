```tyrus
interface Example {
    @unique()
    permissions: string[];
}

const valid: Example = { permissions: ["read", "write"] };
```

```tyrus
const invalid: Example = { permissions: ["read", "write", "read"] }; // [!code error]
```

```text
error: array items must be unique
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { permissions: ["read", "write", "read"] }; // [!code error]
   |                            ^^^^^^^^^^^ @unique()
   |
   = note: validator-decorations-violation
```
