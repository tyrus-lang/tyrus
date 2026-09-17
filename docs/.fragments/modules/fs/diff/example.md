```tyrus
import { diff } from "tyrus:fs";

const result = diff("./dir1", "./dir2");
print(result.added); // ["new.txt"]
print(result.removed); // ["old.txt"]
print(result.modified); // ["changed.txt"]
print(result.unchanged); // ["same.txt"]
```
