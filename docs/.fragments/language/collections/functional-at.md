```tyrus
const colors: string[] = ["red", "green", "blue"];
const last: string = colors.at(-1); // "blue"
```

::: danger error
```tyrus
const colors: string[] = ["red", "green", "blue"];
const last: string = colors.at("x"); // [!code error]
```

```text
error[E0308]: type mismatch for `at`: expected `i64`, found `string`
at /src/main.tyr:2:22
const last: string = colors.at("x");
                     ^^^^^^^^^^^^^^
help: change the value or the annotation so their types match; convert numbers explicitly with `value as <type>`
error[E0308]: type mismatch for `last`: expected `string`, found `string?`
at /src/main.tyr:2:7
const last: string = colors.at("x");
      ^^^^
help: change the value or the annotation so their types match; convert numbers explicitly with `value as <type>`
```
:::
