```tyrus
import { metadata, type FsError } from "tyrus:fs";

try {
    const info = metadata("/nonexistent");
    print(info.size);
} catch (e: FsError) {
    print(e.code); // "ERR_FS_METADATA_FAILED"
    print(e.message);
}
```
