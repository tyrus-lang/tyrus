```tyrus
interface Example {
    @max(100)
    limit: i32;
}

const valid: Example = { limit: 50 };
```

```tyrus
const invalid: Example = { limit: 200 }; // [!code error]
```

```text
error: value must be less than or equal to 100
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { limit: 200 }; // [!code error]
   |                            ^^^^^ @max(100)
   |
   = note: validator-decorations-violation
```
