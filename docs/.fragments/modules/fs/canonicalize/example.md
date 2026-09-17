```tyrus
import { canonicalize } from "tyrus:fs";

const abs = canonicalize("./file.txt");
console.log(abs); // "/home/user/project/file.txt"
```
