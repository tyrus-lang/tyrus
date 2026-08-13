```tyrus
interface Example {
    @statusCode()
    responseCode: u16;
}

const valid: Example = { responseCode: 200 };
```

```tyrus
const invalid: Example = { responseCode: 99 }; // [!code error]
```

```text
error: value must be a valid HTTP status code between 100 and 599
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { responseCode: 99 }; // [!code error]
   |                            ^^^^^^^^^^^^ @statusCode()
   |
   = note: validator-decorations-violation
```
