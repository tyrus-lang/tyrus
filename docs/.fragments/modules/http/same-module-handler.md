```tyrus
import { createRouter, HttpRouter, HttpServer, HttpStatus } from "tyrus:http";

interface UserParams {
    id: string;
}

interface UserResponse {
    id: string;
}

const getUser = async (req, res) => {
    res.status(HttpStatus.Ok).send({ id: req.params.id });
};

const app: HttpRouter = createRouter();

app.get("/users/:id", {
    params: UserParams,
    response: { 200: UserResponse },
    handler: getUser,
});

const main = (): void => {
    const server: HttpServer = app.listen(3000) onfail {
        printError(`${server.code}: ${server.message}`);
        process.exit(1);
    };
    print(`Server listening on port ${server.port()}`);
};
```
