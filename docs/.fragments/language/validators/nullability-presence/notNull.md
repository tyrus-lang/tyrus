```tyrus
interface Example {
    @notNull()
    requiredField: string?;
}

const valid: Example = { requiredField: "hello" };
```

```tyrus
const invalid: Example = { requiredField: null }; // [!code error]
```

```text
error: value must not be null
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { requiredField: null }; // [!code error]
   |                            ^^^^^^^^^^^^ @notNull()
   |
   = note: validator-decorations-violation
```
