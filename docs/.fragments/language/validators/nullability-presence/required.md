```tyrus
interface Example {
    @required()
    mandatoryParam: string;
}

const valid: Example = { mandatoryParam: "present" };
```

```tyrus
const invalid: Example = { /* missing mandatoryParam */ }; // [!code error]
```

```text
error: value is required
  --> src/main.tyr:11:12
   |
11 | const invalid: Example = { /* missing mandatoryParam */ }; // [!code error]
   |                            ^^^^^^^^^^^^^^^^^^^^^^^^^^^ @required()
   |
   = note: validator-decorations-violation
```
