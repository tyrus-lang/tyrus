```tyrus
interface Example {
    @regex(/^[a-z]+$/)
    alphaName: string;
}

const valid: Example = { alphaName: "hello" };
```

```tyrus
const invalid: Example = { alphaName: "user123" }; // [!code error]
```

```text
error: value must match /^[a-z]+$/
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { alphaName: "user123" }; // [!code error]
   |                            ^^^^^^^^^ @regex(/^[a-z]+$/)
   |
   = note: validator-decorations-violation
```
