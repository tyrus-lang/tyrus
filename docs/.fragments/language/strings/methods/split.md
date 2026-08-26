```tyrus
const csv: string = "rust,go,tyrus";
const languages: string[] = csv.split(",");
// ["rust", "go", "tyrus"]

const sentence: string = "hello world";
const words: string[] = sentence.split(" ");
// ["hello", "world"]
```

::: danger error
```tyrus
const csv: string = "rust,go,tyrus";
const languages: string[] = csv.split(42); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:44
   |
 2 | const languages: string[] = csv.split(42);
   |                                       ^^ expected `string`, found `i32`
   |
help: pass a string or `RegExp` separator
```
:::
