```tyrus
interface Example {
    @lengthItems(3)
    coordinates: f64[];
}

const valid: Example = { coordinates: [1.0, 2.0, 3.0] };
```

```tyrus
const invalid: Example = { coordinates: [1.0, 2.0] }; // [!code error]
```

```text
error: array must contain exactly 3 items
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { coordinates: [1.0, 2.0] }; // [!code error]
   |                            ^^^^^^^^^^^ @lengthItems(3)
   |
   = note: validator-decorations-violation
```
