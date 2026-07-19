```text
error[E0308]: mismatched types
  --> src/main.tyr:1:23
   |
 1 | async function bad(): i32 {
   |                       ^^^ async function must return `Promise<T>`
   |
help: change the return type to `Promise<i32>`
```
