```tyrus
import { appendFile, type FsError } from "tyrus:fs";

try {
    await appendFile("log.txt", "new entry\n");
} catch (e: FsError) {
    printError(e.code);     // "ERR_FS_APPEND_FAILED"
    printError(e.message);  // "failed to append to file"
}
```
