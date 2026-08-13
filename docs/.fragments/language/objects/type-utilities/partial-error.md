```text
error[E0308]: mismatched types
  --> src/main.tyr:5:34
   |
 5 | const patch: AccountPatch = { email: 42 };
   |                                      ^^ expected `string`, found `i32`
   |
help: `email` expects a `string` value
```
