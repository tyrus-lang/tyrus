```tyrus
import { readdir, type FsError } from "tyrus:fs";

try {
    const entries = readdir("/nonexistent");
    console.log(entries);
} catch (e: FsError) {
    console.log(e.code); // "ERR_FS_READDIR_FAILED"
    console.log(e.message); // "failed to read directory"
}
```
