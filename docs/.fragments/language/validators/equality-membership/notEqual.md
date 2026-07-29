```tyrus
interface Example {
    @notEqual("deleted")
    accountType: string;
}

const valid: Example = { accountType: "active" };
```

```tyrus
const invalid: Example = { accountType: "deleted" }; // [!code error]
```

```text
error: value must be different from "deleted"
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { accountType: "deleted" }; // [!code error]
   |                            ^^^^^^^^^^^ @notEqual("deleted")
   |
   = note: validator-decorations-violation
```
