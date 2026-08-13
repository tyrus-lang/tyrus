```tyrus
interface Example {
    @range(1, 50)
    offset: i32;
}

const valid: Example = { offset: 25 };
```

```tyrus
const invalid: Example = { offset: 60 }; // [!code error]
```

```text
error: value must be between 1 and 50
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { offset: 60 }; // [!code error]
   |                            ^^^^^^ @range(1, 50)
   |
   = note: validator-decorations-violation
```
