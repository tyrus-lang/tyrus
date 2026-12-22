```tyrus
import { ArchiveSummary, unpackStream } from "tyrus:archive";
import { readFileStream } from "tyrus:fs";

async function restore(): Promise<void> {
    const input = readFileStream("./site.tgz") onfail {
        printError(input.code);
        return;
    };
    const summary = await unpackStream(input, "./restored") onfail {
        printError(summary.code);
        return;
    };
    print(summary.entries); // 3
}
```
