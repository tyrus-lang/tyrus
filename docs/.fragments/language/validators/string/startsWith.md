```tyrus
interface Example {
    @startsWith("user_")
    userId: string;
}

const valid: Example = { userId: "user_abc" };
```

```tyrus
const invalid: Example = { userId: "abc_123" }; // [!code error]
```

```text
error: value must start with "user_"
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { userId: "abc_123" }; // [!code error]
   |                            ^^^^^^ @startsWith("user_")
   |
   = note: validator-decorations-violation
```
