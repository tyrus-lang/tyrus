```tyrus
import { canonicalize } from "tyrus:fs";

const abs = canonicalize("./file.txt");
print(abs); // "/home/user/project/file.txt"
```
