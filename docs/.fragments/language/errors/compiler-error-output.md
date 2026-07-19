```text
error[E0308]: mismatched types
  --> src/main.tyr:1:19
   |
 1 | const maxUsers: u32 = "100";
   |                       ^^^^^ expected `u32`, found `string`
   |
help: convert the value before assigning it to `maxUsers`
```
