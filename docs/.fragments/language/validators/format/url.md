```tyrus
interface Example {
    @url()
    website: string;
}

const valid: Example = { website: "https://example.com" };
```

```tyrus
const invalid: Example = { website: "not-a-url" }; // [!code error]
```

```text
error: value must be a valid URL
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { website: "not-a-url" }; // [!code error]
   |                            ^^^^^^^ @url()
   |
   = note: validator-decorations-violation
```
