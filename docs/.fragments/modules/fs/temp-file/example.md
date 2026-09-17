```tyrus
import { tempFile } from "tyrus:fs";

const path = tempFile();
print(path); // "/tmp/tyrus_abc123.tmp"
```
