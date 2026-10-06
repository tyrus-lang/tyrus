### `src/main.tyr`

```tyrus
import { createRouter, HttpRouter, HttpServer } from "tyrus:http";

const main = async () => {
    const app: HttpRouter = createRouter();

    app.docs({
        title: "Users API",
        version: "0.1.0",
        description: "A user API backed by SQLite.",
    });

    const server: HttpServer = app.listen(3000) onfail {
        printError(`${server.code}: ${server.message}`);
    };

    print(`Server listening on port ${server.port()}`);
};
```

### `src/models/users.tyr`

```tyrus
@model("users")
export interface User {
    @minLength(3)
    name: string;
}
```

### `src/schemas/user.tyr`

```tyrus
export interface UserParams {
    @positive()
    id: i64;
}

export interface CreateUserBody {
    @minLength(3)
    name: string;
}

export interface UserResponse {
    id: i64;
    name: string;
}

export interface ValidationIssue {
    field: string;
    validator: string;
    message: string;
}

export interface UserValidationError {
    statusCode: i32;
    code: string;
    message: string;
    issues: ValidationIssue[];
}

export interface NotFoundError {
    code: string;
    message: string;
}

export interface ApiError {
    code: string;
    message: string;
}
```

### `src/routes/user.tyr`

```tyrus
import { HttpRouter } from "tyrus:http";
import { createUserController, getUserController, listUsersController } from "#/controllers/user";
import { ApiError, CreateUserBody, NotFoundError, UserParams, UserResponse, UserValidationError } from "#/schemas/user";

export const userRoutes = (router: HttpRouter): void => {
    router.get("/users", {
        tags: ["user"],
        response: { 200: UserResponse[], 500: ApiError },
        handler: listUsersController,
    });

    router.get("/users/:id", {
        tags: ["user"],
        params: UserParams,
        response: { 200: UserResponse, 400: UserValidationError, 404: NotFoundError, 500: ApiError },
        handler: getUserController,
    });

    router.post("/users", {
        tags: ["user"],
        body: CreateUserBody,
        response: { 201: UserResponse, 400: UserValidationError, 500: ApiError },
        handler: createUserController,
    });
};
```

### `src/controllers/user.tyr`

```tyrus
import { DbError } from "tyrus:db";
import { HttpStatus } from "tyrus:http";
import { UserResponse } from "#/schemas/user";
import { createUserService, getUserByIdService, listUsersService } from "#/services/user";

export const listUsersController = async (_req, res) => {
    const result: Result<UserResponse[], DbError> = await listUsersService();

    match (result) {
        Ok(users) => {
            res.status(HttpStatus.Ok).send(users);
        }
        Err(error) => {
            printError(`${error.code}: ${error.message}`);
            res.status(HttpStatus.InternalServerError).send({ code: "internal_server_error", message: "Could not load users" });
        }
    }
};

export const getUserController = async (req, res) => {
    const result: Result<User?, DbError> = await getUserByIdService(req.params.id);

    match (result) {
        Ok(user) => {
            if (user) {
                res.status(HttpStatus.Ok).send({ id: user.id, name: user.name });
            } else {
                res.status(HttpStatus.NotFound).send({ code: "user_not_found", message: "User not found" });
            }
        }
        Err(error) => {
            printError(`${error.code}: ${error.message}`);
            res.status(HttpStatus.InternalServerError).send({ code: "internal_server_error", message: "Could not load user" });
        }
    }
};

export const createUserController = async (req, res) => {
    const user = await createUserService(req.body) onfail {
        printError(`${user.code}: ${user.message}`);
        res.status(HttpStatus.InternalServerError).send({ code: "internal_server_error", message: "Could not create user" });
    };

    const response: UserResponse = { id: user.id, name: user.name };
    res.status(HttpStatus.Created).send(response);
};
```

### `src/services/user.tyr`

```tyrus
import { DbError } from "tyrus:db";
import { CreateUserBody, UserResponse } from "#/schemas/user";
import { createUserRepository, findUserByIdRepository, findUsersRepository } from "#/repositories/user";
import { User } from "#/models/users";

export const listUsersService = (): Promise<Result<UserResponse[], DbError>> => findUsersRepository();

export const getUserByIdService = (id: i64): Promise<Result<User?, DbError>> => findUserByIdRepository(id);

export const createUserService = (body: CreateUserBody): Promise<Result<User, DbError>> => createUserRepository(body);
```

### `src/repositories/user.tyr`

```tyrus
import { DbError, db } from "tyrus:db";
import { User } from "#/models/users";
import { CreateUserBody, UserResponse } from "#/schemas/user";

export const findUsersRepository = (): Promise<Result<UserResponse[], DbError>> => {
    return db.query<UserResponse>("SELECT id, name FROM users ORDER BY id", []);
};

export const findUserByIdRepository = (id: i64): Promise<Result<User?, DbError>> => User.findOne({ id });

export const createUserRepository = (body: CreateUserBody): Promise<Result<User, DbError>> => User.insertOne({ name: body.name });
```
