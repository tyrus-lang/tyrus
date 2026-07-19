```text
error[E0382]: use of moved value
  --> src/main.tyr:3:15
   |
 2 | const name: string = "Ada";
   |       ---- move occurs because `name` has type `string`
 3 | const moved: string = name;
   |                       ---- value moved here
 4 | console.log(name);
   |             ^^^^ value used here after move
   |
help: clone the value if you need to use it again
```
