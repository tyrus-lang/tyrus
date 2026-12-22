```tyrus
import { createRouter, HttpReply, HttpRouter, HttpStatus, StreamBody, TextBody } from "tyrus:http";
import { FsError, readFileStream } from "tyrus:fs";
import { ReadableStream } from "tyrus:stream";

const app: HttpRouter = createRouter();

app.get("/recording", {
    response: { 200: StreamBody, 404: TextBody },
    handler: (request, reply): void => {
        const source: ReadableStream<u8[]> = readFileStream("media/recording-source.bin") onfail {
            printError(source.code);
            reply.status(HttpStatus.NotFound).send("recording not found");
            return;
        };
        reply.type("video/mp4").status(HttpStatus.Ok).send(source);
    },
});
```
