```tyrus
interface Example {
    @includes("@")
    handle: string;
}

const valid: Example = { handle: "user@domain" };
```

```tyrus
const invalid: Example = { handle: "no-at-sign" }; // [!code error]
```

```text
error: value must include "@"
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { handle: "no-at-sign" }; // [!code error]
   |                            ^^^^^^ @includes("@")
   |
   = note: validator-decorations-violation
```
