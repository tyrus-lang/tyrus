```tyrus
import { CompressFormat, compressionStream } from "tyrus:compress";
import { readFileStream, writeFileStream } from "tyrus:fs";
import { TransformStream } from "tyrus:stream";

async function compressLog(): Promise<void> {
    const source = readFileStream("./app.log") onfail {
        printError(source.code);
        return;
    };
    const target = writeFileStream("./app.log.gz") onfail {
        printError(target.code);
        return;
    };
    try {
        const gzip: TransformStream<u8[], u8[]> = compressionStream(CompressFormat.Gzip);
        const feeding = source.pipeTo(gzip.writable);
        const draining = gzip.readable.pipeTo(target);
        await feeding;
        await draining;
        print("compressed"); // compressed
    } catch (error: Error) {
        printError(error.message);
    }
}
```
