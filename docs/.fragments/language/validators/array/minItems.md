```tyrus
interface Example {
    @minItems(1)
    tags: string[];
}

const valid: Example = { tags: ["hello"] };
```

```tyrus
const invalid: Example = { tags: [] }; // [!code error]
```

```text
error: array must contain at least 1 items
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { tags: [] }; // [!code error]
   |                            ^^^^ @minItems(1)
   |
   = note: validator-decorations-violation
```
