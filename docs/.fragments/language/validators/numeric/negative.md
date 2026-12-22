```tyrus
interface Example {
    @negative()
    debt: f64;
}

const valid: Example = { debt: -10.0 };
```

::: danger error
```tyrus
const invalid: Example = { debt: 10.0 }; // [!code error]
```

```text
error[E3165]: `@negative()` failed for `debt`: value must be negative
at /src/main.tyr:6:34
const invalid: Example = { debt: 10.0 };
                                 ^^^^
```
:::
