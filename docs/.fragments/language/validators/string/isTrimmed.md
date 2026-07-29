```tyrus
interface Example {
    @isTrimmed()
    title: string;
}

const valid: Example = { title: "no spaces" };
```

```tyrus
const invalid: Example = { title: " spaces " }; // [!code error]
```

```text
error: value must already be trimmed
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { title: " spaces " }; // [!code error]
   |                            ^^^^^ @isTrimmed()
   |
   = note: validator-decorations-violation
```
