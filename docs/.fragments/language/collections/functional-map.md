```tyrus
const prices: f64[] = [9.99, 19.99, 29.99];
const withTax: f64[] = prices.map(price => price * 1.08);
// [10.7892, 21.5892, 32.3892]
```

::: danger error
```tyrus
const prices: f64[] = [9.99, 19.99, 29.99];
const withTax: string[] = prices.map(price => price * 1.08); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:8
   |
 2 | const withTax: string[] = prices.map(price => price * 1.08);
   |        ^^^^^^ expected `string`, found `f64`
   |
help: change the return annotation to `f64[]`
```
:::
