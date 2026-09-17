```tyrus
import { metadata, type FsError } from "tyrus:fs";

try {
    const info = metadata("/nonexistent");
    console.log(info.size);
} catch (e: FsError) {
    console.log(e.code); // "ERR_FS_METADATA_FAILED"
    console.log(e.message);
}
```
