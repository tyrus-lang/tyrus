```tyrus
import { createRouter, HttpError, HttpReply, HttpRequest, HttpRouter, HttpServer, HttpStatus } from "tyrus:http";
import { Mutex } from "tyrus:task";

interface TodoItem {
    id: i64;
    title: string;
    done: boolean;
}

interface TodoListResponse {
    items: TodoItem[];
    total: i32;
}

interface CreateTodoInput {
    @minLength(1)
    title: string;
}

const app: HttpRouter = createRouter();
const todos = Mutex<TodoItem[]>([]);

app.get("/todos", {
    response: { 200: TodoListResponse },
    handler: async (request, reply): Promise<void> => {
        const list = await todos.lock();
        reply.status(HttpStatus.Ok).send({
            items: list.value.copy(),
            total: list.value.length as i32,
        });
    },
});

app.post("/todos", {
    body: CreateTodoInput,
    response: { 201: TodoItem },
    handler: async (request, reply): Promise<void> => {
        const list = await todos.lock();
        const todo: TodoItem = {
            id: list.value.length as i64 + 1,
            title: request.body.title,
            done: false,
        };
        list.value.push(todo.copy());
        reply.status(HttpStatus.Created).send(todo);
    },
});

const main = (): void => {
    const server = app.listen(3000) onfail {
        printError(`${server.code}: ${server.message}`);
    };
    print(`Server listening on port ${server.port()}`);
};
```
