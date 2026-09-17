```tyrus
import { readFileSync, type FsError } from "tyrus:fs";

try {
    const readme: string = readFileSync("README.md");
    print(readme);
} catch (e: FsError) {
    printError(e.code);     // "ERR_FS_READ_FAILED"
    printError(e.message);  // "failed to read file"
}
```
