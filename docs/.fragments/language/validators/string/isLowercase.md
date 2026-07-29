```tyrus
interface Example {
    @isLowercase()
    slug: string;
}

const valid: Example = { slug: "valid-slug" };
```

```tyrus
const invalid: Example = { slug: "Invalid-Slug" }; // [!code error]
```

```text
error: value must already be lowercase
  --> src/main.tyr:11:28
   |
11 | const invalid: Example = { slug: "Invalid-Slug" }; // [!code error]
   |                            ^^^^ @isLowercase()
   |
   = note: validator-decorations-violation
```
