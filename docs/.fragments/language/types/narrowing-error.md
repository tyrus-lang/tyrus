```text
error[E0308]: mismatched types
  --> src/main.tyr:6:12
   |
 4 | const large: i64 = 9000;
   |            --- expected because of this
 5 |
 6 | takesI32(large);
   |            ^^^^^ expected `i32`, found `i64`
   |
help: try converting the value: `large as i32`
```
