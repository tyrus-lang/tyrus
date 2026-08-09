```tyrus
import { readFileSync, type FsError } from "tyrus:fs";

try {
    const readme: string = readFileSync("README.md");
    console.log(readme);
} catch (e: FsError) {
    console.error(e.code);     // "ERR_FS_READ_FAILED"
    console.error(e.message);  // "failed to read file"
}
```
