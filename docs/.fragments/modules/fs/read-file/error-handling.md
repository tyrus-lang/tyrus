```tyrus
import { readFile, type FsError } from "tyrus:fs";

try {
    const readme: string = await readFile("README.md");
    console.log(readme);
} catch (e: FsError) {
    console.error(e.code);     // "ERR_FS_READ_FAILED"
    console.error(e.message);  // "failed to read file"
}
```
