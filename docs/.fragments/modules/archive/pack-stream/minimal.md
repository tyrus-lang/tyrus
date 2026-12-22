```tyrus
import { ArchiveError, ArchiveFormat, packStream } from "tyrus:archive";
import { FsError, writeFileStream } from "tyrus:fs";
import { ReadableStream } from "tyrus:stream";

async function backup(): Promise<void> {
    const file = writeFileStream("./site.tgz") onfail {
        printError(file.code);
        return;
    };
    try {
        const archive: ReadableStream<u8[]> = packStream("./site", ArchiveFormat.TarGz);
        await archive.pipeTo(file);
        print("packed"); // packed
    } catch (error: ArchiveError | FsError) {
        printError(error.code);
    }
}
```
