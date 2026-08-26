```tyrus
const days: string[] = ["Mon", "Tue", "Wed"];
const reversed: string[] = days.toReversed();
// ["Wed", "Tue", "Mon"]
// days is unchanged
```

::: danger error
```tyrus
const days: string[] = ["Mon", "Tue", "Wed"];
const reversed: i32[] = days.toReversed(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:20
   |
 2 | const reversed: i32[] = days.toReversed();
   |                 ^^^ expected `string`, found `i32`
   |
help: change the annotation to `string[]`
```
:::
