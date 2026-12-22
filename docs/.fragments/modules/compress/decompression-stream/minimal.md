```tyrus
import { CompressError, decompressionStream } from "tyrus:compress";
import { FsError, readFileStream, writeFileStream } from "tyrus:fs";
import { TransformStream } from "tyrus:stream";

async function restoreLog(): Promise<void> {
    const source = readFileStream("./app.log.gz") onfail {
        printError(source.code);
        return;
    };
    const target = writeFileStream("./restored.log") onfail {
        printError(target.code);
        return;
    };
    try {
        const gunzip: TransformStream<u8[], u8[]> = decompressionStream();
        const feeding = source.pipeTo(gunzip.writable);
        const draining = gunzip.readable.pipeTo(target);
        await feeding;
        await draining;
        print("restored"); // restored
    } catch (error: FsError | CompressError) {
        printError(error.code);
    }
}
```
