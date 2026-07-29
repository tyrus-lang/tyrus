```tyrus
interface Example {
    @ipv6()
    ipv6Host: string;
}

const valid: Example = { ipv6Host: "::1" };
```

```tyrus
const invalid: Example = { ipv6Host: "not-ipv6" }; // [!code error]
```

```text
error: value must be a valid IPv6 address
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { ipv6Host: "not-ipv6" }; // [!code error]
   |                            ^^^^^^^^^ @ipv6()
   |
   = note: validator-decorations-violation
```
