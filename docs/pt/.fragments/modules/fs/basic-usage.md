```tyrus
import { readdir } from "tyrus:fs";

const entries = readdir("."); // DirEntry[]
for (const entry of entries) {
    print(entry.name, entry.type); // "src" DirEntryType.Directory
}
```
