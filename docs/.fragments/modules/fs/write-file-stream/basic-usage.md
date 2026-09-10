```tyrus
import { FsError, writeFileStream } from "tyrus:fs";
import { WritableStream } from "tyrus:stream";

function openOutput(): WritableStream<u8[]>? {
    try {
        return writeFileStream("archive.bin");
    } catch (error: FsError) {
        console.error(error.code, error.message);
        return;
    }
}
```
