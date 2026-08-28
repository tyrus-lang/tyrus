```tyrus
import { replace } from "tyrus:memory";

function main(): void {
    let source: string = "new value";
    let destination: string = "old value";
    const oldText: string = replace(destination, source);
    print(source); // [!code error]
    print(destination);
    print(oldText);
}
```

```text
error[E0382]: use of moved value: `source`
at src/main.tyr:7:11
    print(source);
          ^^^^^^ value moved here
at src/main.tyr:6:50
    const oldText: string = replace(destination, source);
                                                 ^^^^^^ `source` is moved here
help: use `destination` or `oldText` after `replace(destination, source)`
```
