```tyrus
const sentences: string[] = ["hello world", "goodbye moon"];
const words: string[] = sentences.flatMap(sentence => sentence.split(" "));
// ["hello", "world", "goodbye", "moon"]
```

::: danger error
```tyrus
const sentences: string[] = ["hello world", "goodbye moon"];
const words: string[] = sentences.flatMap(sentence => sentence); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:54
   |
 2 | const words: string[] = sentences.flatMap(sentence => sentence);
   |                                                       ^^^^^^^^ expected `string[]`, found `string`
   |
help: the flatMap callback must return an array
```
:::
