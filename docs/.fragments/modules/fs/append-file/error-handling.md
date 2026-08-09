```tyrus
import { appendFile, type FsError } from "tyrus:fs";

try {
    await appendFile("log.txt", "new entry\n");
} catch (e: FsError) {
    console.error(e.code);     // "ERR_FS_APPEND_FAILED"
    console.error(e.message);  // "failed to append to file"
}
```
