```tyrus
import { ArchiveError, unpack } from "tyrus:archive";

async function extract(): Promise<void> {
    try {
        await unpack("./upload.zip", "./out");
    } catch (error) {
        if (error is ArchiveError) {
            printError(error.code); // ERR_ARCHIVE_UNSAFE_LINK
            printError(error.entry ?? ""); // docs/latest
        }
    }
}
```
