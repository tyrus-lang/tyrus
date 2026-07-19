```text
error[E0669]: await used outside of async function
  --> src/main.tyr:7:23
   |
 7 |     const value: i32 = await getData();
   |                       ^^^^^
   |
help: mark the enclosing function as `async`
```
