```tyrus
const fruits: string[] = ["apple", "banana", "cherry"];

for (const [index, fruit] of fruits.entries()) {
    console.log(`${index}: ${fruit}`);
    // 0: apple
    // 1: banana
    // 2: cherry
}
```

::: danger error
```tyrus
const fruits: string[] = ["apple", "banana", "cherry"];
const entries: [i64, string][] = fruits.entries(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:20
   |
 2 | const entries: [i64, string][] = fruits.entries();
   |                    ^^^^^^^^^^^^ expected `[i64, string][]`, found iterable of `[i64, string]`
   |
help: use `for...of` to destructure entries
```
:::
