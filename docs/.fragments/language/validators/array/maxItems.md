```tyrus
interface Example {
    @maxItems(10)
    selectedIds: i32[];
}

const valid: Example = { selectedIds: [1, 2, 3] };
```

```tyrus
const invalid: Example = { selectedIds: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11] }; // [!code error]
```

```text
error: array must contain at most 10 items
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { selectedIds: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11] }; // [!code error]
   |                            ^^^^^^^^^^^ @maxItems(10)
   |
   = note: validator-decorations-violation
```
