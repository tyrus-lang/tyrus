```tyrus
interface Example {
    @maxLength(20)
    displayName: string;
}

const valid: Example = { displayName: "Ada Lovelace" };
```

::: danger error
```tyrus
const invalid: Example = { displayName: "Augusta Ada King, Countess of Lovelace" }; // [!code error]
```

```text
error[E3165]: `@maxLength(20)` failed for `displayName`: value must contain at most 20 characters
at /src/main.tyr:6:41
const invalid: Example = { displayName: "Augusta Ada King, Countess of Lovelace" };
                                        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```
:::
