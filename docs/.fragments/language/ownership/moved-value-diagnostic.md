```text
Compiling hello-tyrus v0.1.0 (debug)
error[E0382]: use of moved value: `greeting`
at /home/titenq/dev/tyrus/hello-tyrus/example1.tyr:4:13
console.log(greeting); 
            ^^^^^^^^
at /home/titenq/dev/tyrus/hello-tyrus/example1.tyr:2:22
const copy: string = greeting;
                     ^^^^^^^^ value moved here; borrow `greeting` instead if it must remain usable
help: borrow `greeting` at the move site if it must remain usable later
help: for example: `const copy: &string = &greeting;`
```
