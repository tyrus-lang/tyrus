```tyrus
import { createRouter, HttpError, HttpReply, HttpRequest, HttpResponse, HttpRouter, HttpStatus } from "tyrus:http";

interface BookParams {
    id: string;
}

interface BookResponse {
    title: string;
    pages: i32;
}

function requireDocsToken(request: HttpRequest): HttpResponse | true {
    if (request.headers.includes("x-docs-token")) {
        return true;
    }
    return { statusCode: HttpStatus.Forbidden, body: "", cookies: "" };
}

const main = (): void => {
    const app: HttpRouter = createRouter();
    app.docs({ title: "Library API", version: "1.0.0", preHandler: [requireDocsToken] });
    app.get("/books/:id", {
        params: BookParams,
        response: { 200: BookResponse },
        handler: (request, reply): void => {
            reply.status(HttpStatus.Ok).send({ title: request.params.id, pages: 320 });
        },
    });
    try {
        app.listen(3000);
    } catch (error: HttpError) {
        console.error(error.code);
    }
};
```
