```tyrus
import { tempDir } from "tyrus:fs";

const dir = tempDir();
console.log(dir.path); // "/tmp"
```
