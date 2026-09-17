```tyrus
const email: string = "user@example.com";
const atSign: i64 = email.search(/@/); // 4
```

::: danger error
```tyrus
const email: string = "user@example.com";
const atSign: i64 = email.search("@"); // [!code error]
```

```text
error[E0308]: type mismatch for `search`: expected `Regex`, found `string`
at /src/main.tyr:2:21
const atSign: i64 = email.search("@");
                    ^^^^^^^^^^^^^^^^^
help: change the value or the annotation so their types match; convert numbers explicitly with `value as <type>`
error[E0308]: type mismatch for `atSign`: expected `i64`, found `i32`
at /src/main.tyr:2:7
const atSign: i64 = email.search("@");
      ^^^^^^
help: `i32` does not convert to `i64` on its own; write the conversion explicitly with `as i64`
```
:::
