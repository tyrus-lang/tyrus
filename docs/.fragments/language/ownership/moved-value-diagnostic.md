```text
error[E0382]: use of moved value
  --> src/main.tyr:4:13
   |
 1 | const greeting: string = "hello";
   |       -------- move occurs because `greeting` has type `string`
 2 | const copy: string = greeting;
   |                      -------- value moved here
 4 | console.log(greeting);
   |             ^^^^^^^^ value used here after move
   |
help: clone the value if you need to use it again
```
