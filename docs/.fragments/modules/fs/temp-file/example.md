```tyrus
import { tempFile } from "tyrus:fs";

const path = tempFile();
console.log(path); // "/tmp/tyrus_abc123.tmp"
```
