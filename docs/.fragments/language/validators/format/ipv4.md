```tyrus
interface Example {
    @ipv4()
    localhost: string;
}

const valid: Example = { localhost: "127.0.0.1" };
```

```tyrus
const invalid: Example = { localhost: "999.999.999.999" }; // [!code error]
```

```text
error: value must be a valid IPv4 address
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { localhost: "999.999.999.999" }; // [!code error]
   |                            ^^^^^^^^^ @ipv4()
   |
   = note: validator-decorations-violation
```
