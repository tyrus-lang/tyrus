```tyrus
import { ArchiveError, unpack } from "tyrus:archive";

async function extractUpload(): Promise<void> {
    try {
        await unpack("./untrusted.zip", "./workspace/upload");
    } catch (error: ArchiveError) {
        printError(error.code); // ERR_ARCHIVE_PATH_ESCAPE
        printError(error.entry ?? ""); // ../../.bashrc
    }
}
```
