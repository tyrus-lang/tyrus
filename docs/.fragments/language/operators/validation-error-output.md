```text
error[E0001]: validation failed for `age`
  --> src/main.tyr:10:32
   |
 6 |     @min(18)
   |           - minimum value is 18
 7 |     age: i32;
   |           --- field declared here
10 | const user: User = loose as User;
   |                                ^^^^ cannot assert `Loose` as `User`: field `age` value `1` fails `@min(18)`
   |
help: build the `User` through a validated constructor
```
