```tyrus
interface Example {
    @port()
    serverPort: i32;
}

const valid: Example = { serverPort: 8080 };
```

```tyrus
const invalid: Example = { serverPort: 80 }; // [!code error]
```

```text
error: value must be a registered port between 1024 and 49151
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { serverPort: 80 }; // [!code error]
   |                            ^^^^^^^^^^ @port()
   |
   = note: validator-decorations-violation
```
