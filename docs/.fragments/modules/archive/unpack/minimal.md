```tyrus
import { ArchiveError, unpack } from "tyrus:archive";

async function extract(): Promise<void> throws ArchiveError {
    await unpack("./upload.zip", "./workspace/upload");
}
```
