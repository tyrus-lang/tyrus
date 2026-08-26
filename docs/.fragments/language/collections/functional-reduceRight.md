```tyrus
const letters: string[] = ["a", "b", "c", "d"];
const reversed: string = letters.reduceRight(
  (acc, letter) => acc + letter, "",
);
// "dcba"
```

::: danger error
```tyrus
const letters: string[] = ["a", "b", "c", "d"];
const reversed: i64 = letters.reduceRight((acc, letter) => acc + letter, ""); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:20
   |
 2 | const reversed: i64 = letters.reduceRight((acc, letter) => acc + letter, "");
   |                    ^^^ expected `string`, found `i64`
   |
help: the accumulator type matches the initial value type; change the annotation to `string`
```
:::
