```tyrus
import { sleep } from "tyrus:task";

function main(): void {
    sleep(-1); // [!code error]
}
```

```text
error[E0308]: type mismatch for argument 1 of `sleep`: expected `u64`, found `negative integer literal`
at /src/main.tyr:4:11
    sleep(-1);
          ^^
help: change the value or the annotation so their types match; convert numbers explicitly with `value as <type>`
```
