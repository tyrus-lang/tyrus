# Implementação da arquitetura API na rsts

## Visão geral

Este documento define um plano de implementação para a arquitetura oficial de APIs HTTP na linguagem rsts.

A proposta é oferecer uma experiência familiar para desenvolvedores TypeScript/Fastify, mas com validações, tipagem, segurança e geração nativa usando o compilador da rsts.

A API pública deve ser exposta por:

```rsts
import { createRouter, HttpStatus, HttpReply, HttpError } from "rsts:http";
```

A implementação interna pode usar:

```text
Tokio + Axum + Hyper + Tower
```

como backend Rust, mas isso deve ser completamente implícito para o usuário. O usuário não configura Axum/Tokio no `rsts.json`.

---

## Objetivos

- Criar APIs HTTP com estrutura profissional usando `rsts new --api`.
- Validar `params`, `query`, `headers`, `cookies` e `body` na rota, antes do controller.
- Usar `schemas/` para interfaces de entrada/saída com Validator Decorations.
- Usar `models/` para entidades e modelos de domínio.
- Manter controllers simples, sem `try/catch`.
- Permitir services com `try/catch` para transformar erros.
- Fazer o runtime HTTP capturar `throw HttpError.*` e retornar JSON para o cliente.
- Usar `reply.status(HttpStatus.Ok).send(data)` como API oficial de resposta.
- Exigir que controllers enviem resposta com `reply.status(...).send(...)`.
- Permitir inferência implícita de `Promise<void>` em controllers async que usam `reply`.
- Garantir que repositories normalizem respostas do banco para `T`, `T?` ou `throw DatabaseError`.
- Evitar que detalhes brutos do banco vazem para service/controller.
- Integrar com `rsts-lint` para regras de arquitetura.
- Integrar com OpenAPI e Swagger UI futuramente.

---

## Estrutura criada por `rsts new --api`

Comando:

```bash
rsts new my-api --api
```

Estrutura sugerida:

```text
my-api/
  rsts.json
  rsts-fmt.json
  rsts-lint.json
  src/
    main.rsts

    routes/
      user.rsts

    controllers/
      user.rsts

    services/
      user.rsts

    repositories/
      user.rsts

    models/
      user.rsts

    schemas/
      user.rsts
```

Como cada camada já possui sua própria pasta, não é necessário repetir o nome da camada no arquivo.

Preferido:

```text
routes/user.rsts
controllers/user.rsts
services/user.rsts
repositories/user.rsts
```

Evitar:

```text
routes/user.route.rsts
controllers/user.controller.rsts
services/user.service.rsts
repositories/user.repository.rsts
```

---

## Separação de responsabilidades

### `routes/`

Responsável por:

- declarar rotas;
- declarar método HTTP;
- declarar schemas de `params`, `query`, `body`, `response`;
- associar rota ao controller.

Não deve conter:

- regra de negócio;
- acesso ao banco;
- lógica complexa;
- `try/catch`.

---

### `controllers/`

Responsável por:

- receber dados já validados;
- chamar services;
- mapear sucesso para HTTP;
- enviar resposta com `reply.status(...).send(...)`.

Não deve conter:

- acesso direto ao banco;
- regra de negócio pesada;
- `try/catch` para erros esperados;
- validação manual de body/params/query.

---

### `services/`

Responsável por:

- regra de negócio;
- orquestração entre repositories;
- autorização de domínio;
- transformação de erros técnicos em erros HTTP;
- `throw HttpError.*` em erros esperados.

Pode conter:

- `try/catch`;
- decisões de negócio;
- chamadas a múltiplos repositories;
- chamadas a serviços externos.

Não deve conter:

- `reply`;
- `HttpReply`;
- `.send()`;
- resposta HTTP de sucesso.

---

### `repositories/`

Responsável por:

- acesso ao banco;
- SQL;
- queries;
- decodificação de rows;
- normalização da resposta do banco.

O repository só deve entregar ao service:

```text
T
T?
throw DatabaseError
```

Nunca deve entregar:

```rsts
{ status: "error" }
```

ou qualquer payload bruto do banco.

---

### `models/`

Responsável por entidades e modelos de domínio.

Exemplo:

```rsts
export interface User {
    id: i64;
    name: string;
    email: string;
    createdAt: DateTime;
}
```

---

### `schemas/`

Responsável por contratos de entrada e saída da API.

Exemplo:

```rsts
export interface CreateUserBody {
    @minLength(3)
    name: string;

    @email()
    email: string;
}

export interface GetUserParams {
    @positive()
    id: i64;
}

export interface UserResponse {
    id: i64;
    name: string;
    email: string;
}
```

---

## Exemplo completo — GET `/users/:id`

### `models/user.rsts`

```rsts
export interface User {
    id: i64;
    name: string;
    email: string;
    createdAt: DateTime;
}
```

### `schemas/user.rsts`

```rsts
export interface GetUserParams {
    @positive("ID inválido")
    id: i64;
}

export interface UserResponse {
    id: i64;
    name: string;
    email: string;
}

export interface GenericError {
    statusCode: HttpStatus;
    error: string;
    message: string;
}
```

### `repositories/user.rsts`

```rsts
export const findById = async (
    id: i64
): Promise<User?> => {
    try {
        const user: User? = await sql`
            SELECT *
            FROM users
            WHERE id = ${id}
        `;

        return user;
    } catch (error) {
        throw DatabaseError.QueryFailed("Failed to find user by id");
    }
};
```

Regra:

```text
0 linhas        → null
1 linha válida  → User
erro banco      → throw DatabaseError
decode inválido → throw DatabaseError.DecodeFailed
```

### `services/user.rsts`

```rsts
export const getUserService = async (
    id: i64
): Promise<User> => {
    try {
        const user = await userRepository.findById(id);

        if (user == null) {
            throw HttpError.NotFound("User not found");
        }

        return user;
    } catch (error) {
        if (error instanceof HttpError) {
            throw error;
        }

        throw HttpError.InternalServerError("Failed to get user");
    }
};
```

Regra:

```text
Service retorna User ou lança erro.
Service não retorna User?.
```

### `controllers/user.rsts`

```rsts
export const getUser = async (
    params: GetUserParams,
    reply: HttpReply<UserResponse>
) => {
    const user = await getUserService(params.id);

    reply.status(HttpStatus.Ok).send({
        id: user.id,
        name: user.name,
        email: user.email,
    });
};
```

O retorno `Promise<void>` é inferido automaticamente porque:

- a função é `async`;
- ela usa `reply.status(...).send(...)`;
- não retorna dados diretamente.

### `routes/user.rsts`

```rsts
router.get("/users/:id", {
    params: GetUserParams,
    response: UserResponse,
    handler: getUser,
});
```

Fluxo:

```text
Request
  ↓
Route match
  ↓
Validate params: GetUserParams
  ↓
Controller
  ↓
Service
  ↓
Repository
  ↓
Success: reply.status(HttpStatus.Ok).send(UserResponse)
  ↓
Error: runtime HTTP catches HttpError and returns JSON
```

---

## Exemplo completo — POST `/users`

### `schemas/user.rsts`

```rsts
export interface CreateUserBody {
    @minLength(3)
    name: string;

    @email()
    email: string;
}

export interface UserResponse {
    id: i64;
    name: string;
    email: string;
}
```

### `repositories/user.rsts`

```rsts
export const findByEmail = async (
    email: string
): Promise<User?> => {
    try {
        const user: User? = await sql`
            SELECT *
            FROM users
            WHERE email = ${email}
        `;

        return user;
    } catch (error) {
        throw DatabaseError.QueryFailed("Failed to find user by email");
    }
};

export const create = async (
    body: CreateUserBody
): Promise<User> => {
    try {
        const user: User = await sql`
            INSERT INTO users (name, email)
            VALUES (${body.name}, ${body.email})
            RETURNING *
        `;

        return user;
    } catch (error) {
        throw DatabaseError.QueryFailed("Failed to create user");
    }
};
```

### `services/user.rsts`

```rsts
export const createUserService = async (
    body: CreateUserBody
): Promise<User> => {
    try {
        const existing = await userRepository.findByEmail(body.email);

        if (existing != null) {
            throw HttpError.Conflict("User already exists");
        }

        return await userRepository.create(body);
    } catch (error) {
        if (error instanceof HttpError) {
            throw error;
        }

        throw HttpError.InternalServerError("Failed to create user");
    }
};
```

### `controllers/user.rsts`

```rsts
export const createUser = async (
    body: CreateUserBody,
    reply: HttpReply<UserResponse>
) => {
    const user = await createUserService(body);

    reply.status(HttpStatus.Created).send({
        id: user.id,
        name: user.name,
        email: user.email,
    });
};
```

### `routes/user.rsts`

```rsts
router.post("/users", {
    body: CreateUserBody,
    response: UserResponse,
    handler: createUser,
});
```

---

## API oficial de resposta

A API preferida para respostas HTTP será:

```rsts
reply.status(HttpStatus.Ok).send(data);
```

Exemplos:

```rsts
reply.status(HttpStatus.Ok).send(users);
reply.status(HttpStatus.Created).send(user);
reply.status(HttpStatus.NoContent).send();
```

Evitar:

```rsts
reply.status(HttpStatus.Ok);
return user;
```

Evitar:

```rsts
return {
    statusCode: HttpStatus.Ok,
    user
};
```

Decisão:

```text
Controller responde usando reply.status(...).send(...).
Service não envia resposta de sucesso.
```

---

## `HttpStatus`

Criar enum nativo oficial:

```rsts
export enum HttpStatus: i32 {
    Ok = 200,
    Created = 201,
    Accepted = 202,
    NoContent = 204,

    BadRequest = 400,
    Unauthorized = 401,
    Forbidden = 403,
    NotFound = 404,
    Conflict = 409,
    UnprocessableEntity = 422,

    InternalServerError = 500,
}
```

Uso:

```rsts
reply.status(HttpStatus.Ok).send(users);
throw HttpError.NotFound("User not found");
```

Evitar:

```rsts
reply.status(200).send(users);
```

Regra de lint opcional:

```text
http-no-raw-status-code
```

---

## `HttpReply<T>`

`HttpReply<T>` deve saber o tipo esperado de resposta.

Exemplo:

```rsts
reply: HttpReply<UserResponse>
```

Então:

```rsts
reply.status(HttpStatus.Ok).send(userResponse);
```

é válido.

Mas:

```rsts
reply.status(HttpStatus.Ok).send("abc");
```

gera erro.

Diagnóstico:

```text
error[http-response-type-mismatch]: reply.send expects UserResponse, found string
```

---

## Obrigatoriedade do `send()`

Em controllers HTTP, o compilador deve verificar que todo caminho de sucesso envia resposta.

Válido:

```rsts
export const getUsers = async (
    reply: HttpReply<UserResponse[]>
) => {
    const users = await getUsersService();

    reply.status(HttpStatus.Ok).send(users);
};
```

Inválido:

```rsts
export const getUsers = async (
    reply: HttpReply<UserResponse[]>
) => {
    const users = await getUsersService();

    reply.status(HttpStatus.Ok);
};
```

Erro:

```text
error[http-missing-send]: status was set but no response was sent
```

Inválido:

```rsts
export const getUsers = async (
    reply: HttpReply<UserResponse[]>
) => {
    const users = await getUsersService();
};
```

Erro:

```text
error[http-missing-response]: not all success paths send an HTTP response
```

---

## Evitar duplo `send()`

Inválido:

```rsts
reply.status(HttpStatus.Ok).send(users);
reply.status(HttpStatus.Ok).send(users);
```

Erro:

```text
error[http-response-already-sent]: response was already sent
```

Fase inicial: implementar como lint.
Fase futura: implementar com análise de fluxo no checker.

---

## Validação na rota

A rota deve validar antes do controller.

Exemplo:

```rsts
router.get("/users/:id", {
    params: GetUserParams,
    response: UserResponse,
    handler: getUser,
});
```

Fluxo:

```text
1. Match route
2. Extract params
3. Convert types
4. Run Validator Decorations
5. If invalid, return 400
6. If valid, call controller
```

O controller recebe `params` já validado.

---

## Erros de validação

Erro de body/params/query deve retornar automaticamente:

```json
{
  "statusCode": 400,
  "error": "Bad Request",
  "message": "Validation failed",
  "issues": [
    {
      "field": "id",
      "validator": "positive",
      "message": "ID inválido"
    }
  ]
}
```

---

## Error handler global

O runtime HTTP da rsts deve capturar erros lançados por services, controllers, validators e runtime.

### `HttpError`

```rsts
throw HttpError.NotFound("User not found");
throw HttpError.Conflict("User already exists");
throw HttpError.BadRequest("Invalid input");
```

Resposta:

```json
{
  "statusCode": 404,
  "error": "Not Found",
  "message": "User not found"
}
```

### `DatabaseError`

Se um `DatabaseError` escapar até o runtime HTTP, ele deve ser tratado como 500, sem vazar detalhes internos.

Resposta:

```json
{
  "statusCode": 500,
  "error": "Internal Server Error",
  "message": "Internal server error"
}
```

Detalhes podem ir para log estruturado, não para o cliente.

### Erro inesperado

Qualquer erro não tratado:

```json
{
  "statusCode": 500,
  "error": "Internal Server Error",
  "message": "Internal server error"
}
```

---

## Repository como barreira de tradução

O banco pode retornar muitos formatos, erros ou comportamentos diferentes.

O repository deve normalizar tudo.

### Repository pode entregar ao service:

```text
T
T?
throw DatabaseError
```

### Repository não deve entregar ao service:

```text
payload bruto do banco
{ status: "error" }
string de erro
objeto desconhecido
row não decodificada
```

---

## Casos do repository

### 0 linhas

```text
return null (não tem null no rsts, o que fazer nesse caso?)
```

para métodos `find*`.

Exemplo:

```rsts
findById(): Promise<User?>
```

### 1 linha válida

```text
return User
```

### Mais linhas que o esperado

Se a query espera uma linha única:

```text
throw DatabaseError.UnexpectedRowCount
```

### Erro de conexão

```text
throw DatabaseError.ConnectionFailed
```

### Timeout

```text
throw DatabaseError.Timeout
```

### Erro de decode

```text
throw DatabaseError.DecodeFailed
```

### Constraint violation

```text
throw DatabaseError.UniqueConstraint
throw DatabaseError.ForeignKeyViolation
```

---

## Service transforma erros

O service transforma erros técnicos em erros esperados de HTTP.

Exemplo:

```rsts
try {
    return await userRepository.create(body);
} catch (error) {
    if (error instanceof DatabaseError.UniqueConstraint) {
        throw HttpError.Conflict("User already exists");
    }

    throw HttpError.InternalServerError("Failed to create user");
}
```

Regra:

```text
Service decide o significado de negócio.
Repository só sabe persistência.
```

---

## Controller sem `try/catch`

Controller ideal:

```rsts
export const getUser = async (
    params: GetUserParams,
    reply: HttpReply<UserResponse>
) => {
    const user = await getUserService(params.id);

    reply.status(HttpStatus.Ok).send({
        id: user.id,
        name: user.name,
        email: user.email,
    });
};
```

Não precisa:

```rsts
try {
   ...
} catch {
   ...
}
```

O runtime HTTP captura.

---

## Service com `try/catch`

Service pode usar `try/catch`:

```rsts
export const getUserService = async (
    id: i64
): Promise<User> => {
    try {
        const user = await userRepository.findById(id);

        if (user == null) {
            throw HttpError.NotFound("User not found");
        }

        return user;
    } catch (error) {
        if (error instanceof HttpError) {
            throw error;
        }

        throw HttpError.InternalServerError("Failed to get user");
    }
};
```

---

## Repository com `try/catch`

Repository deve capturar erros brutos do banco e converter para `DatabaseError`.

```rsts
export const findById = async (
    id: i64
): Promise<User?> => {
    try {
        const user: User? = await sql`
            SELECT *
            FROM users
            WHERE id = ${id}
        `;

        return user;
    } catch (error) {
        throw DatabaseError.QueryFailed("Failed to find user by id");
    }
};
```

---

## Axum/Tokio por baixo dos panos

O usuário usa:

```rsts
import { createRouter } from "rsts:http";
```

Internamente:

```text
rsts:http
  ↓
rsts HTTP adapter
  ↓
Axum
  ↓
Tower
  ↓
Hyper
  ↓
Tokio
```

(Me explique o que vai fazer o Axum, Tower, Hyper e Tokio)

Isso não aparece no `rsts.json`.

Não usar:

```json
{
  "runtime": {
    "http": "axum",
    "async": "tokio"
  }
}
```

A implementação é detalhe interno da linguagem.

---

## `rsts new --api`

Deve gerar exemplo funcional com:

- rota GET;
- rota POST;
- rota PUT;
- rota PATCH;
- rota DELETE;
- schemas;
- controller;
- service;
- repository;
- model;
- error handler global implícito;
- `reply.status(...).send(...)`;
- `HttpStatus`;
- Validator Decorations;
- `rsts-lint.json`.

---

## Regras recomendadas para `rsts-lint`

```json
{
  "repository-only-db-access": "error",
  "controller-no-db-access": "error",
  "route-no-business-logic": "warn",
  "controller-no-try-catch": "warn",
  "service-no-reply": "error",
  "repository-no-http-error": "warn",
  "controller-must-send-response": "error",
  "http-no-raw-status-code": "warn",
  "api-no-verb-in-path": "warn",
  "api-prefer-resource-nouns": "warn",
  "api-prefer-plural-resources": "info",
  "no-layer-skip": "warn",
  "no-upward-imports": "error"
}
```

---

## Regras de camadas

### `repository-only-db-access`

Somente `repositories/` podem acessar banco.

Proibido em controller/service:

```rsts
const users = await sql`SELECT * FROM users`;
```

### `controller-no-db-access`

Controller não acessa banco diretamente.

### `service-no-reply`

Service não pode receber `HttpReply`.

Proibido:

```rsts
export const createUserService = async (
    body: CreateUserBody,
    reply: HttpReply
) => {}
```

### `repository-no-http-error`

Repository não deve lançar `HttpError`.

Proibido:

```rsts
throw HttpError.NotFound("User not found");
```

Preferido:

```rsts
throw DatabaseError.QueryFailed(...);
```

ou retornar `null`, dependendo da operação.

### `controller-no-try-catch`

Controller não deve capturar erro esperado.

Proibido:

```rsts
try {
    ...
} catch (error) {
    reply.status(HttpStatus.InternalServerError).send(...)
}
```

### `controller-must-send-response`

Todo controller deve chamar:

```rsts
reply.status(...).send(...);
```

em todos os caminhos de sucesso.

---

## Regras REST

### `api-no-verb-in-path`

Avisar:

```text
/editUser
/createUser
/deleteUser
/getUsers
```

Sugerir:

```text
PUT /users/:id
POST /users
DELETE /users/:id
GET /users
```

### `api-prefer-resource-nouns`

Preferir:

```text
/users
/products
/orders
```

Evitar:

```text
/createUser
/editProduct
```

### `api-prefer-plural-resources`

Preferir:

```text
/users
/products
/orders
```

Em vez de:

```text
/user
/product
/order
```

---

## OpenAPI

A partir da rota:

```rsts
router.post("/users", {
    body: CreateUserBody,
    response: UserResponse,
    handler: createUser,
});
```

A rsts pode gerar:

```text
POST /users
requestBody: CreateUserBody
responses:
  201:
    schema: UserResponse
  400:
    schema: ValidationError
  409:
    schema: GenericError
  500:
    schema: GenericError
```

O status de sucesso pode ser inferido do controller:

```rsts
reply.status(HttpStatus.Created).send(...)
```

---

## Diagnósticos

### Controller sem send

```text
error[controller-must-send-response]: controller does not send an HTTP response
```

### Service usando reply

```text
error[service-no-reply]: services cannot depend on HttpReply

help: return data or throw HttpError from the service
```

### Repository lançando HttpError

```text
warning[repository-no-http-error]: repository should not throw HttpError

help: throw DatabaseError or return null and let the service decide
```

### Rota com verbo no path

```text
warning[api-no-verb-in-path]: avoid verbs in REST paths

found:
POST /createUser

help:
POST /users
```

---

## Roadmap de implementação

### Fase 1 — API pública `rsts:http`

- Criar `HttpStatus`.
- Criar `HttpReply<T>`.
- Criar `HttpError`.
- Criar `createRouter`.
- Criar `reply.status(...).send(...)`.

### Fase 2 — `rsts new --api`

- Gerar estrutura de pastas.
- Gerar exemplo GET.
- Gerar exemplo POST.
- Gerar `schemas/`, `models/`, `controllers/`, `services/`, `repositories/`.

### Fase 3 — validação na rota

- Integrar Validator Decorations.
- Validar `params`.
- Validar `query`.
- Validar `body`.
- Retornar 400 automático.

### Fase 4 — controller typing

- Inferir `Promise<void>`.
- Tipar `HttpReply<T>`.
- Validar `send(T)`.
- Validar obrigatoriedade de `send`.

### Fase 5 — error handler global

- Capturar `HttpError`.
- Capturar `DatabaseError`.
- Capturar erro inesperado.
- Responder JSON padronizado.
- Logar erro interno sem vazar detalhes.

### Fase 6 — adapter Axum

- Converter rotas rsts para Axum.
- Mapear params/query/body.
- Mapear resposta.
- Integrar Tokio.
- Integrar middleware base.

### Fase 7 — repository normalization

- Criar tipos `DatabaseError`.
- Criar helpers de decode.
- Garantir `T`, `T?` ou `throw DatabaseError`.
- Impedir retorno de payload bruto do banco.

### Fase 8 — lint de arquitetura

- Implementar regras de camadas.
- Implementar regras REST.
- Implementar regras HTTP.
- Integrar com `rsts-lint.json`.

### Fase 9 — OpenAPI

- Gerar schemas.
- Ler status de `reply.status(...)`.
- Gerar respostas de erro padrão.
- Gerar Swagger UI.

---

## Testes positivos

### Controller correto

```rsts
export const getUsers = async (
    reply: HttpReply<UserResponse[]>
) => {
    const users = await getUsersService();

    reply.status(HttpStatus.Ok).send(users);
};
```

### Service correto

```rsts
export const getUserService = async (
    id: i64
): Promise<User> => {
    const user = await userRepository.findById(id);

    if (user == null) {
        throw HttpError.NotFound("User not found");
    }

    return user;
};
```

### Repository correto

```rsts
export const findById = async (
    id: i64
): Promise<User?> => {
    const user: User? = await sql`
        SELECT *
        FROM users
        WHERE id = ${id}
    `;

    return user;
};
```

---

## Testes negativos

### Controller sem send

```rsts
export const getUsers = async (
    reply: HttpReply<UserResponse[]>
) => {
    const users = await getUsersService();
};
```

### Service usando reply

```rsts
export const getUsersService = async (
    reply: HttpReply<UserResponse[]>
) => {};
```

### Repository retornando status error

```rsts
export const findById = async (
    id: i64
): Promise<User> => {
    return {
        status: "error"
    };
};
```

### Repository lançando HttpError

```rsts
throw HttpError.NotFound("User not found");
```

### Controller acessando banco

```rsts
export const getUsers = async (
    reply: HttpReply<UserResponse[]>
) => {
    const users = await sql`
        SELECT *
        FROM users
    `;

    reply.status(HttpStatus.Ok).send(users);
};
```

---

## Decisões finais

- `rsts:http` é a API pública.
- Axum/Tokio são detalhes internos.
- Nada de configurar Axum/Tokio no `rsts.json`.
- Controllers respondem com `reply.status(HttpStatus.X).send(data)`.
- Controllers não precisam declarar `Promise<void>` explicitamente.
- Controllers não usam `try/catch` para erro esperado.
- Services podem usar `try/catch`.
- Services retornam dados no sucesso e lançam `HttpError` no erro.
- Repositories normalizam banco para `T`, `T?` ou `throw DatabaseError`.
- Repository não retorna payload bruto nem `{ status: "error" }`.
- Validação de `params`, `query` e `body` acontece na rota antes do controller.
- `schemas/` é a pasta oficial para DTOs/contratos de entrada e saída.
- `models/` é a pasta oficial para entidades/modelos de domínio.
- `rsts-lint` deve validar regras de arquitetura.
