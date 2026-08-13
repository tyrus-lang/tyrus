```tyrus
interface Example {
    @minLength(3)
    username: string;
}

const valid: Example = { username: "abc" };
```

```tyrus
const invalid: Example = { username: "ab" }; // [!code error]
```

```text
error: value must contain at least 3 characters
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { username: "ab" }; // [!code error]
   |                            ^^^^^^^^ @minLength(3)
   |
   = note: validator-decorations-violation
```
