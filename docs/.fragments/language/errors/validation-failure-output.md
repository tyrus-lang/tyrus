```text
error[E0001]: validation failed for `name`
  --> src/main.tyr:6:33
   |
 2 |     @minLength(3)
   |                - minimum length is 3
 3 |     name: string;
   |           ------ field declared here
 6 | const input: UserInput = { name: "Al" };
   |                                  ^^^^ value `"Al"` has length 2, expected at least 3
   |
help: provide a value with at least 3 characters
```
