```tyrus
interface Example {
    @endsWith(".md")
    fileName: string;
}

const valid: Example = { fileName: "readme.md" };
```

```tyrus
const invalid: Example = { fileName: "readme.txt" }; // [!code error]
```

```text
error: value must end with ".md"
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { fileName: "readme.txt" }; // [!code error]
   |                            ^^^^^^^^ @endsWith(".md")
   |
   = note: validator-decorations-violation
```
