```text
warning[prefer-const]: variable `retries` is never reassigned
  --> src/main.tyr:1:5
  |
1 | let retries: u32 = 3;
  |     ^^^^^^^
  |
help: use `const` instead of `let`
```
