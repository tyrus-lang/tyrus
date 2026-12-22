```tyrus
import { fetch, FetchOptions, HttpClientResponse, HttpError } from "tyrus:http";
import { FsError, readFileStream } from "tyrus:fs";
import { ReadableStream } from "tyrus:stream";

async function upload(url: string): Promise<void> {
    const source: ReadableStream<u8[]> = readFileStream("media/recording-source.bin") onfail {
        printError(source.code);
        return;
    };
    const response: HttpClientResponse = await fetch.post(url, { bodyStream: source }) onfail {
        printError(response.code);
        return;
    };
    print(response.status());
    response.close();
}
```
