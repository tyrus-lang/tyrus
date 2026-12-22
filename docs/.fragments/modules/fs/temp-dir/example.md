```tyrus
import { TempDir, tempDir } from "tyrus:fs";

const dir = tempDir();
print(dir.path); // "/tmp"
```
