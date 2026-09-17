```tyrus
import { readlink } from "tyrus:fs";

const target = readlink("./link");
console.log(target); // "/path/to/original"
```
