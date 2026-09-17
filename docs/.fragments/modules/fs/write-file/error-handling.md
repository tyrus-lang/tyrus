```tyrus
import { writeFile, type FsError } from "tyrus:fs";

try {
    await writeFile("message.txt", "hello from tyrus");
} catch (e: FsError) {
    printError(e.code);     // "ERR_FS_WRITE_FAILED"
    printError(e.message);  // "failed to write file"
}
```
