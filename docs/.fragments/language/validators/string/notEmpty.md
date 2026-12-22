```tyrus
interface Example {
    @notEmpty()
    firstName: string;
}

const valid: Example = { firstName: "John" };
```

::: danger error
```tyrus
const invalid: Example = { firstName: "" }; // [!code error]
```

```text
error[E3165]: `@notEmpty()` failed for `firstName`: value must not be empty
at /src/main.tyr:6:39
const invalid: Example = { firstName: "" };
                                      ^^
```
:::
