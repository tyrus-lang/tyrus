```tyrus
import { fetch, HttpClientStreamResponse, HttpError } from "tyrus:http";
import { ReadableStream, StreamError } from "tyrus:stream";

async function openDownload(url: string): Promise<Result<ReadableStream<u8[]>, HttpError>> {
    const response: HttpClientStreamResponse = await fetch.stream(url)?;
    const body: ReadableStream<u8[]> = await response.stream();
    // The body keeps the transfer open, so the response can be closed here.
    response.close();
    return Ok(body);
}

async function readAll(body: ReadableStream<u8[]>): Promise<i32> {
    let total: i32 = 0;
    let open: boolean = true;
    while (open) {
        const chunk: u8[]? = await body.read();
        if (chunk) {
            total += chunk.length as i32;
        } else {
            open = false;
        }
    }
    return total;
}

async function main(): Promise<void> {
    const body = await openDownload("https://files.example.invalid/report.csv") onfail {
        printError(`${body.code}: ${body.message}`);
        return;
    };
    try {
        const size: i32 = await readAll(body);
        print(size);
    } catch (error: HttpError | StreamError) {
        printError(error.code);
    }
}
```
