```tyrus
const letter: string = "A";
const code: u32 = letter.charCodeAt(0); // 65
```

::: danger error
```tyrus
const letter: string = "A";
const code: u32 = letter.charCodeAt("0"); // [!code error]
```

```text
error[E0308]: type mismatch for `charCodeAt`: expected `usize`, found `string`
at /src/main.tyr:2:19
const code: u32 = letter.charCodeAt("0");
                  ^^^^^^^^^^^^^^^^^^^^^^
help: change the value or the annotation so their types match; convert numbers explicitly with `value as <type>`
error[E0308]: type mismatch for `code`: expected `u32`, found `i32`
at /src/main.tyr:2:7
const code: u32 = letter.charCodeAt("0");
      ^^^^
help: `i32` does not convert to `u32` on its own; write the conversion explicitly with `as u32`
```
:::
