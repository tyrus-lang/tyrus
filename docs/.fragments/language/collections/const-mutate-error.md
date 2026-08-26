```tyrus
const fixed: i32[] = [1, 2, 3];

fixed.push(4); // [!code error]
```

```text
error[E0596]: cannot borrow `fixed` as mutable, as it is not declared as mutable
  --> src/main.tyr:2:1
   |
 1 | const fixed: i32[] = [1, 2, 3];
   | ----- help: change this to `let`
 2 | fixed.push(4);
   | ^^^^^ cannot borrow as mutable
   |
help: calling a mutating method on a `const` value is not allowed
```
