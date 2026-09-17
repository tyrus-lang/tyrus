```tyrus
import { readdir, type FsError } from "tyrus:fs";

try {
    const entries = readdir("/nonexistent");
    print(entries);
} catch (e: FsError) {
    print(e.code); // "ERR_FS_READDIR_FAILED"
    print(e.message); // "failed to read directory"
}
```
