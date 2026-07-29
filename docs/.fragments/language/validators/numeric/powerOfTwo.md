```tyrus
interface Example {
    @powerOfTwo()
    bufferSize: u32;
}

const valid: Example = { bufferSize: 8 };
```

```tyrus
const invalid: Example = { bufferSize: 3 }; // [!code error]
```

```text
error: value must be a power of two
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { bufferSize: 3 }; // [!code error]
   |                            ^^^^^^^^^^ @powerOfTwo()
   |
   = note: validator-decorations-violation
```
