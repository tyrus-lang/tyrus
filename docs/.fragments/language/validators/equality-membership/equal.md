```tyrus
interface Example {
    @equal("active")
    status: string;
}

const valid: Example = { status: "active" };
```

```tyrus
const invalid: Example = { status: "inactive" }; // [!code error]
```

```text
error: value must be equal to "active"
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { status: "inactive" }; // [!code error]
   |                            ^^^^^^ @equal("active")
   |
   = note: validator-decorations-violation
```
