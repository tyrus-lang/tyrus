```tyrus
import { FsError, readFileStream } from "tyrus:fs";
import { ReadableStream } from "tyrus:stream";

function openInput(): ReadableStream<u8[]>? {
    try {
        return readFileStream("video.mp4");
    } catch (error: FsError) {
        console.error(error.code, error.message);
        return;
    }
}
```
