```tyrus
const temperatures: f64[] = [36.5, 37.0, 36.8];
const allNormal: boolean = temperatures.every(t => t >= 36.0 && t <= 37.5);
// true
```

::: danger error
```tyrus
const temperatures: f64[] = [36.5, 37.0, 36.8];
const allNormal: boolean = temperatures.every(t => t + 1); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:52
   |
 2 | const allNormal: boolean = temperatures.every(t => t + 1);
   |                                                    ^^^^^^ expected `boolean`, found `f64`
   |
help: the every predicate must return a `boolean`
```
:::
