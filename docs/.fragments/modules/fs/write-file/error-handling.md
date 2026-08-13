```tyrus
import { writeFile, type FsError } from "tyrus:fs";

try {
    await writeFile("message.txt", "hello from tyrus");
} catch (e: FsError) {
    console.error(e.code);     // "ERR_FS_WRITE_FAILED"
    console.error(e.message);  // "failed to write file"
}
```
