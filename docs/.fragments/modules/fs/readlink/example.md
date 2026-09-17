```tyrus
import { readlink } from "tyrus:fs";

const target = readlink("./link");
print(target); // "/path/to/original"
```
