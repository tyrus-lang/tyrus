```tyrus
import { ArchiveError, pack } from "tyrus:archive";

async function packTwice(): Promise<void> {
    try {
        await pack("./release", "./release.zip");
        await pack("./release", "./release.zip");
    } catch (error: ArchiveError) {
        printError(error.code); // ERR_ARCHIVE_DESTINATION_EXISTS
    }
}
```
