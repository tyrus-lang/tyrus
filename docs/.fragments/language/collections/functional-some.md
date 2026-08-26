```tyrus
const ages: i32[] = [15, 22, 17, 30];
const hasMinor: boolean = ages.some(age => age < 18);
// true
```

::: danger error
```tyrus
const ages: i32[] = [15, 22, 17, 30];
const hasMinor: boolean = ages.some(age => age * 2); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:45
   |
 2 | const hasMinor: boolean = ages.some(age => age * 2);
   |                                             ^^^^^^^^ expected `boolean`, found `i32`
   |
help: the some predicate must return a `boolean`
```
:::
