```tyrus
interface Example {
    @notEmptyItems()
    members: string[];
}

const valid: Example = { members: ["user1"] };
```

```tyrus
const invalid: Example = { members: [] }; // [!code error]
```

```text
error: array must not be empty
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { members: [] }; // [!code error]
   |                            ^^^^^^^ @notEmptyItems()
   |
   = note: validator-decorations-violation
```
