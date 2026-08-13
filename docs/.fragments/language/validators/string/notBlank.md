```tyrus
interface Example {
    @notBlank()
    bio: string;
}

const valid: Example = { bio: "Hello" };
```

```tyrus
const invalid: Example = { bio: "   " }; // [!code error]
```

```text
error: value must not be blank
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { bio: "   " }; // [!code error]
   |                            ^^^ @notBlank()
   |
   = note: validator-decorations-violation
```
