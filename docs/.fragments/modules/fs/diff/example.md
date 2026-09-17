```tyrus
import { diff } from "tyrus:fs";

const result = diff("./dir1", "./dir2");
console.log(result.added); // ["new.txt"]
console.log(result.removed); // ["old.txt"]
console.log(result.modified); // ["changed.txt"]
console.log(result.unchanged); // ["same.txt"]
```
