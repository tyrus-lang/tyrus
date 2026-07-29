```tyrus
interface Example {
    @ip()
    clientIp: string;
}

const valid: Example = { clientIp: "192.168.1.1" };
```

```tyrus
const invalid: Example = { clientIp: "999.999.999.999" }; // [!code error]
```

```text
error: value must be a valid IP address
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { clientIp: "999.999.999.999" }; // [!code error]
   |                            ^^^^^^^^ @ip()
   |
   = note: validator-decorations-violation
```
