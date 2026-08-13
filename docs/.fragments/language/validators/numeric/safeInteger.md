```tyrus
interface Example {
    @safeInteger()
    largeId: f64;
}

const valid: Example = { largeId: 9007199254740992 };
```

```tyrus
const invalid: Example = { largeId: 9007199254740993 }; // [!code error]
```

```text
error: value must be a safe integer
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { largeId: 9007199254740993 }; // [!code error]
   |                            ^^^^^^^ @safeInteger()
   |
   = note: validator-decorations-violation
```
