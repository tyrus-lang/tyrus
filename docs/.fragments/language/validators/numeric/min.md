```tyrus
interface Example {
    @min(1)
    pageSize: u32;
}

const valid: Example = { pageSize: 5 };
```

```tyrus
const invalid: Example = { pageSize: 0 }; // [!code error]
```

```text
error: value must be greater than or equal to 1
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { pageSize: 0 }; // [!code error]
   |                            ^^^^^^^^ @min(1)
   |
   = note: validator-decorations-violation
```
