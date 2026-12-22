```tyrus
import { createRouter, HttpCacheOptions, HttpReply, HttpReplyOptions, HttpRouter, HttpStatus, TextBody } from "tyrus:http";
import { Instant, instantFrom, TemporalError } from "tyrus:temporal";

interface UserResponse {
    id: i64;
}

const app: HttpRouter = createRouter();

app.get("/users/1", {
    response: { 200: UserResponse, 500: TextBody },
    handler: (request, reply): void => {
        const modified: Instant = instantFrom("2026-09-03T12:00:00Z") onfail {
            reply.status(HttpStatus.InternalServerError).send("the date is not valid");
            return;
        };
        const cache: HttpCacheOptions = { etag: "users-v1", lastModified: modified, control: "private, max-age=60" };
        const options: HttpReplyOptions = { cache };
        reply.status(HttpStatus.Ok).send({ id: 1 }, options);
    },
});
```
