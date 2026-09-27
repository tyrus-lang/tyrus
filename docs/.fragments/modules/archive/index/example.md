```tyrus
import { ArchiveError, ArchiveSummary, pack, unpack } from "tyrus:archive";

async function backup(): Promise<void> {
    try {
        const packed: ArchiveSummary = await pack("./documents", "./backup.zip");
        print(packed.entries); // 12

        const restored: ArchiveSummary = await unpack("./backup.zip", "./restored");
        print(restored.bytes); // 48213
    } catch (error: ArchiveError) {
        printError(error.code); // ERR_ARCHIVE_NOT_FOUND
    }
}
```
