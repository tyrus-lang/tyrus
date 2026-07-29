```tyrus
interface Example {
    @uuid()
    sessionId: string;
}

const valid: Example = { sessionId: "550e8400-e29b-41d4-a716-446655440000" };
```

```tyrus
const invalid: Example = { sessionId: "not-a-uuid" }; // [!code error]
```

```text
error: value must be a valid UUID
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { sessionId: "not-a-uuid" }; // [!code error]
   |                            ^^^^^^^^^ @uuid()
   |
   = note: validator-decorations-violation
```
