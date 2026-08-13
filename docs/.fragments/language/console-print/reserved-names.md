```tyrus
function print(label: string): void { // [!code error]
    console.log("custom:", label);
}
```
```text
error[parse] in `src/main.tyr`: `print` is an ambient builtin in tyrus and cannot be redeclared
```
