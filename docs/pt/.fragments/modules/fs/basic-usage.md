```tyrus
import { readdir } from "tyrus:fs";

const entries = readdir("."); // DirEntry[]
for (const entry of entries) {
    console.log(entry.name, entry.type); // "src" DirEntryType.Directory
}
```
