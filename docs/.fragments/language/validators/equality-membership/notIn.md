```tyrus
interface Example {
    @notIn(["admin", "superadmin"])
    role: string;
}

const valid: Example = { role: "user" };
```

```tyrus
const invalid: Example = { role: "admin" }; // [!code error]
```

```text
error: value must not be one of ["admin", "superadmin"]
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { role: "admin" }; // [!code error]
   |                            ^^^^ @notIn(["admin", "superadmin"])
   |
   = note: validator-decorations-violation
```
