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

Fase inicial: implementar como lint. Fase futura: implementar com análise de fluxo no checker.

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

O runtime HTTP da rsts deve separar erro de linguagem/runtime de erro esperado da API.

### Erro de linguagem/runtime

Erro de linguagem/runtime representa falha inesperada ou falha de segurança da execução:

- overflow;
- divisão por zero;
- unwrap de `null`;
- panic interno;
- bug do código gerado;
- erro inesperado que escapou do controller.

Fora de HTTP, esse erro deve abortar em `stderr` com status diferente de zero. Dentro de HTTP, esse erro deve virar `500 Internal Server Error` sem vazar detalhes internos para o cliente.

### Erro esperado da API como valor

Erro esperado da API não deve usar `throw` como caminho principal. Ele deve ser criado como valor com `HttpError` e enviado pelo controller usando `reply.error(...)`.

`HttpError` é parte da API pública de `rsts:http` e deve ser importado pelo desenvolvedor:

```rsts
import { HttpError, HttpStatus } from "rsts:http";
```

Exemplo de uso no controller:

```rsts
if (user == null) {
    return reply.error(HttpError.NotFound("User not found"));
}
```

O desenvolvedor digita `HttpError.NotFound("User not found")`; o status code já vem embutido no construtor `NotFound`.

Atalhos oficiais iniciais:

```rsts
HttpError.BadRequest("Invalid input");
HttpError.Unauthorized("Invalid token");
HttpError.Forbidden("Access denied");
HttpError.NotFound("User not found");
HttpError.Conflict("User already exists");
HttpError.UnprocessableEntity("Invalid user data");
HttpError.InternalServerError("Internal server error");
```

Resposta:

```json
{
  "statusCode": 404,
  "error": "not_found",
  "message": "User not found"
}
```

`HttpError` não é classe, não usa `new Error`, não é exception e não é panic. É uma factory nativa/stdlib da rsts para criar um valor de erro HTTP esperado.

### `HttpError.custom`

Quando os atalhos oficiais não cobrirem o caso do domínio, o desenvolvedor pode criar um erro específico com `custom`.

Assinatura:

```rsts
HttpError.custom(status: HttpStatus, errorCode: string, message: string)
```

Exemplo:

```rsts
return reply.error(
    HttpError.custom(
        HttpStatus.TooManyRequests,
        "rate_limit_exceeded",
        "Too many requests"
    )
);
```

Parâmetros:

- `status`: status HTTP importado de `rsts:http`, por exemplo `HttpStatus.TooManyRequests`.
- `errorCode`: código estável do erro para máquinas, clientes e frontend tratarem sem depender do texto.
- `message`: mensagem humana do erro.

Resposta gerada:

```json
{
  "statusCode": 429,
  "error": "rate_limit_exceeded",
  "message": "Too many requests"
}
```

Atalho equivalente:

```rsts
HttpError.NotFound("User not found")
```

é equivalente a:

```rsts
HttpError.custom(HttpStatus.NotFound, "not_found", "User not found")
```

### Validação do `errorCode`

O segundo parâmetro de `HttpError.custom` deve ser chamado de `errorCode` na documentação, no hover, na completion e nos diagnósticos.

Quando o `errorCode` for literal, ele deve ser validado em compile-time pelo checker e também no editor via LSP/VS Code.

Regra:

```text
^[a-z][a-z0-9_]*$
```

Permitido:

- começa com letra minúscula;
- usa apenas ASCII `a-z`, `0-9` e `_`;
- usa snake_case.

Proibido:

- acentos;
- espaços;
- hífen;
- camelCase;
- PascalCase;
- começar com número;
- qualquer caractere fora de ASCII `a-z`, `0-9` e `_`.

Válidos:

```rsts
"rate_limit_exceeded"
"subscription_expired"
"invalid_user_data"
"email_already_exists"
```

Inválidos:

```rsts
"RateLimitExceeded"
"rate-limit-exceeded"
"usuário_invalido"
"123_error"
"invalid user"
```

Diagnóstico:

```text
error[http-invalid-error-code]: HTTP error code must be snake_case ASCII

help: use "rate_limit_exceeded"
```

O campo no JSON de resposta deve continuar se chamando `error`, mesmo que o parâmetro da API se chame `errorCode`.

### `DatabaseError`

`DatabaseError` representa erro técnico de persistência. O repository pode retornar ou propagar esse erro internamente, mas ele não deve ser retornado diretamente ao cliente.

O service deve transformar erro técnico em erro esperado de API quando houver significado de negócio claro:

```rsts
if (databaseError.code == "unique_constraint") {
    return HttpError.Conflict("User already exists");
}
```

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

### Decisões da Fase 0

- A API antiga baseada em `handler(request: &HttpRequest): HttpResponse` deve ser removida da superfície pública.
- A única API pública oficial para rotas deve ser declarativa, no estilo Fastify com ZodTypeProvider.
- Toda rota deve usar objeto de configuração com `params`, `query`, `headers`, `cookies`, `body`, `response` e `handler` quando aplicável.
- Os schemas devem ficar em `schemas/` e ser interfaces rsts com Validator Decorations.
- A validação deve acontecer no router antes do controller; se `params`, `query`, `headers`, `cookies` ou `body` falharem, o controller não deve ser chamado.
- O controller deve receber um objeto de request tipado inferido pelo router a partir dos schemas declarados na rota, sem repetir manualmente os mesmos argumentos do objeto da rota.
- A resposta deve usar `reply.status(HttpStatus.X).send(data)` com `HttpStatus`; status code numérico cru não deve ser a API recomendada.
- `response` deve começar completo, aceitando mapeamento por status code desde a primeira implementação da API nova.
- A validação de response deve ocorrer em compile-time quando possível e em runtime quando necessário; falha de response deve virar erro interno sem vazar detalhe.
- Toda implementação final da nova API HTTP deve ser documentada no `README.md`; a documentação da API antiga deve ser removida ou substituída.

Exemplo oficial desejado:

```rsts
router.post("/users", {
    body: CreateUserBody,
    params: CreateUserParams,
    headers: AuthHeaders,
    response: {
        201: UserResponse,
        400: ValidationError,
        409: GenericError,
        500: GenericError,
    },
    handler: createUser,
});
```

Controller com request tipado inferido pelo router:

```rsts
export const createUser = async (
    request,
    reply: HttpReply<UserResponse>
) => {
    const user = await createUserService(request.body);
    reply.status(HttpStatus.Created).send(user);
};
```

Regra de inferência:

```text
request.body    -> CreateUserBody
request.params  -> CreateUserParams
request.headers -> AuthHeaders
```

---

## Passo-a-passo de implementação com checks

Este checklist deve guiar a implementação incremental da arquitetura API, evitando tentar entregar toda a superfície de uma vez. Marque cada item somente depois de implementado, testado, documentado e validado com exemplo executável quando a mudança alterar a superfície pública da linguagem.

### Fase 0 — Decisão de contrato HTTP

- [x] Decidir remover a API antiga baseada em `handler(request: &HttpRequest): HttpResponse` da superfície pública.
- [x] Decidir que a API oficial será declarativa, no estilo Fastify com ZodTypeProvider.
- [x] Decidir que `reply.status(...).send(...)` com `HttpStatus` será a API oficial de resposta.
- [x] Decidir que `router.get(path, handler)` não continuará como API pública paralela.
- [x] Decidir que schemas de `body`, `params`, `query`, `headers`, `cookies` e `response` serão declarados no objeto da rota.
- [x] Decidir que a validação no router deve bloquear a chamada do controller em caso de falha.
- [x] Decidir que `response` deve suportar mapeamento completo por status code desde a primeira versão da API nova.
- [x] Confirmar que Axum/Tokio/Hyper/Tower seguem como detalhe interno e não entram no `rsts.json`.
- [x] Atualizar `README.md` para remover a documentação da API antiga quando a nova API estiver implementada.

### Fase 1 — Substituir a API HTTP antiga pela nova base pública

- [x] Remover ou tornar interno o suporte público a `HttpRequest` e `HttpResponse` como modelo principal de handler.
- [x] Implementar `createRouter` como ponto de entrada da API declarativa.
- [x] Garantir que métodos HTTP aceitem apenas `router.method(path, routeOptions)` na superfície pública.
- [x] Garantir diagnósticos estáveis para método HTTP inexistente, aridade inválida, objeto de rota inválido, handler incompatível e path inválido.
- [x] Garantir que falhas de startup HTTP sejam emitidas em stderr e retornem status diferente de zero.
- [x] Garantir que saída normal do servidor não suje stdout quando isso prejudicar scripts e captura por pipe.
- [x] Adicionar ou atualizar testes de semantic analysis para todos os métodos de `HttpRouter`.
- [x] Adicionar ou atualizar testes de codegen/runtime para rotas GET, POST, CORS e porta inválida.
- [x] Atualizar o exemplo de API em `rsts new --api` para refletir exatamente a API pública suportada nesta fase.

### Fase 2 — Contrato declarativo de rotas

- [x] Implementar suporte semântico para `router.get(path, { response, handler: handler })` como forma declarativa mínima.
- [x] Implementar suporte semântico para `params`, `query`, `headers`, `cookies`, `body` e `response` no objeto de rota.
- [x] Implementar request de controller tipado por inferência a partir dos schemas declarados na rota.
- [x] Validar que `handler` recebe o request inferido e retorna um dos schemas declarados em `response`.
- [x] Suportar `response` como objeto mapeado por status code, por exemplo `{ 200: UserResponse, 404: GenericError }`.
- [x] Rejeitar campos desconhecidos no objeto de rota com diagnóstico preciso.
- [x] Rejeitar schema inexistente ou incompatível com diagnóstico preciso.
- [x] Definir e testar como rotas declarativas convivem com `all`, `head`, `options`, `connect` e `trace`.
- [x] Atualizar completion do LSP para a nova forma declarativa.
- [ ] Implementar hover completo de `HttpRouteOptions` quando o tipo público existir como builtin/documentação do LSP. Item pendente pelo motivo de o tipo público ainda não existir como builtin/documentação compartilhada para o LSP.
- [x] Integrar `HttpReply` tipado como segundo argumento do handler depois da Fase 4.

### Fase 2.1 — Consolidação do contrato declarativo de rotas

- [x] Criar um contrato interno de rota compartilhado entre checker, codegen e runtime com `method`, `path`, `params`, `query`, `headers`, `cookies`, `body`, `response` e `handler`.
- [x] Validar status code em `response` com faixa HTTP válida `100..=599`.
- [x] Rejeitar status code duplicado em `response` com diagnóstico preciso.
- [x] Validar que path params declarados na rota, por exemplo `/users/:id`, existem no schema `params`.
- [x] Validar que campos obrigatórios do schema `params` existem no path quando a rota usa path params.
- [x] Definir que campos extras obrigatórios em `params` são erro antes da extração runtime.
- [x] Normalizar headers no runtime de forma case-insensitive, preservando schema escrito em formato estável, preferencialmente lowercase.
- [x] Definir normalização de `query` e `cookies`: `query` usa o último valor repetido, valor ausente vira string vazia, e `cookies` são strings extraídas do header `Cookie`.
- [x] Definir formato único do erro automático `400` para falhas de parse, conversão e Validator Decorations.
- [x] Decidir e documentar que a API pública aceita handler nomeado e handler inline.
- [x] Implementar suporte de codegen/runtime para handler nomeado, por exemplo `handler: getUser`.
- [x] Implementar suporte de codegen/runtime para handler inline, por exemplo `handler: (request) => ({ id: request.params.id })`.
- [x] Adicionar testes semânticos, codegen e runtime cobrindo handler nomeado e inline.
- [x] Atualizar `README.md` com exemplos dos dois estilos de handler.

### Fase 3 — Extração e validação de entrada HTTP

- [x] Implementar extração de path params para rotas como `/users/:id`.
- [x] Implementar parsing e tipagem de query string.
- [x] Implementar parsing de body JSON com erro 400 padronizado quando o JSON for inválido.
- [x] Integrar Validator Decorations em `params`.
- [x] Integrar Validator Decorations em `query`.
- [x] Integrar Validator Decorations em `body`.
- [x] Integrar Validator Decorations em `headers`.
- [x] Integrar Validator Decorations em `cookies`.
- [x] Retornar 400 automático com corpo JSON padronizado para falhas de parse, conversão e validação de entrada.
- [x] Incluir campo `issues` no erro automático `400`, inicialmente vazio até os validators retornarem detalhes estruturados por campo.
- [ ] Preencher `issues` com `field`, `validator` e `message` quando os predicates de Validator Decorations expuserem essa informação sem abortar. Item pendente pelo motivo de os predicates de Validator Decorations ainda não exporem falhas estruturadas por campo sem abortar.
- [x] Garantir que validação de entrada não aborte o processo e responda HTTP corretamente.
- [ ] Adicionar testes runtime de ponta a ponta para sucesso e falha de `params`, `query`, `headers`, `cookies` e `body`. Item pendente pelo motivo de a cobertura atual validar partes específicas, mas ainda faltar um cenário runtime integrado para todos os canais de entrada HTTP.

### Fase 4 — `HttpStatus`, `HttpReply<T>` e resposta tipada

- [x] Implementar `HttpStatus` como enum nativo exportado por `rsts:http` com os status iniciais suportados.
- [x] Implementar `HttpReply<T>` como tipo público.
- [x] Implementar `reply.status(HttpStatus.X).send(value)`.
- [x] Validar no checker que `send(value)` recebe o schema correspondente ao status informado.
- [x] Validar no checker que `reply.status(200)` gera erro ou warning forte, pois a API oficial deve usar `HttpStatus`.
- [x] Implementar `reply.status(HttpStatus.NoContent).send()` sem body.
- [x] Definir comportamento para headers de resposta antes de estabilizar a API: nesta fase não há API pública para headers de resposta; o runtime continua enviando JSON com `content-type` padrão.
- [x] Definir que cada handler HTTP pode ter apenas um `reply.status(...)` e um `reply.send(...)`; cookies, headers e outros metadados devem entrar na mesma chain antes de `status().send()`.
- [x] Garantir que response schema valide a saída antes de enviar ao cliente.
- [x] Garantir que status não declarado no objeto `response` gere diagnóstico.
- [x] Adicionar testes positivos e negativos para `HttpReply<T>`.

### Fase 5.1 — Análise sequencial de controllers e remoção do retorno direto

- [x] Remover o retorno direto de schema como API pública de handlers HTTP.
- [x] Exigir handlers no formato `(request, reply): void` para rotas declarativas.
- [x] Manter `reply.status(HttpStatus.X).send(value)` como único caminho público de resposta de sucesso.
- [x] Detectar controller sequencial que termina sem `send()`.
- [x] Detectar `reply.status(...)` sem `.send(...)`.
- [x] Detectar duplo `send()` em caminhos claramente sequenciais.
- [x] Adicionar diagnósticos específicos `http-reply-required`, `http-missing-response`, `http-missing-send` e `http-response-already-sent`.
- [x] Atualizar testes positivos e negativos para o contrato público com `HttpReply<T>`.
- [x] Documentar no `README.md` que handlers HTTP usam `(request, reply): void` e não retornam objetos de resposta diretamente.

### Fase 5.2 — Análise completa de fluxo de controllers

- [ ] Inferir `Promise<void>` para controllers async que usam `reply`. Item pendente pelo motivo de o compilador ainda não preservar `async`/`await` na AST e no checker.
- [x] Tratar branches simples com `if`, `else`, `return` e `throw`.
- [x] Garantir que todos os caminhos de sucesso em branches enviem uma resposta.
- [x] Detectar duplo `send()` mesmo em branches mutuamente exclusivos, pois a API pública aceita apenas uma finalização de resposta por handler.
- [x] Detectar duplo `status()` no mesmo handler.
- [x] Começar casos complexos como lint quando a análise de fluxo do checker ainda não for suficiente.
- [x] Garantir diagnóstico com range/label útil para os casos implementados nesta fase.
- [x] Adicionar `help:` objetivo para diagnósticos HTTP quando `CheckDiagnostic` suportar help estruturado como `AnalysisDiagnostic`.

### Fase 5.3 — Metadados de resposta no `HttpReply`

- [x] Implementar `reply.setCookie(name, value)` como método de preparação da resposta antes de `status().send()`.
- [x] Implementar `reply.clearCookie(name)` como método de preparação da resposta antes de `status().send()`.
- [ ] Implementar `CookieOptions` para `reply.setCookie(name, value, options)` e `reply.clearCookie(name, options)`. Item pendente pelo motivo de a superfície pública desses atributos ainda precisar ser definida e serializada no runtime.
- [x] Definir se headers customizados serão suportados por `reply.header(name, value)` e/ou `reply.headers(object)`: nesta fase não há API pública de headers customizados.
- [x] Se headers customizados forem suportados, validar nomes e valores para evitar caracteres inválidos e inconsistência com headers gerados automaticamente: não aplicável nesta fase porque headers customizados não são públicos.
- [x] Manter `content-type: application/json; charset=utf-8` automático para respostas JSON, permitindo override apenas se a fase de serialização não JSON for implementada.
- [x] Garantir que métodos de metadados possam ser encadeados várias vezes, mas que `status()` e `send()` continuem permitidos apenas uma vez por handler.
- [x] Atualizar README com exemplos públicos de `setCookie`, `clearCookie` e headers quando essas APIs forem implementadas.

### Fase 6 — `HttpError` e error handler global

- [x] Implementar `HttpError` como valor esperado de API importado de `rsts:http`, não como classe, exception ou panic.
- [x] Implementar construtores como `BadRequest`, `Unauthorized`, `Forbidden`, `NotFound`, `Conflict`, `UnprocessableEntity` e `InternalServerError`.
- [x] Implementar `HttpError.custom(status: HttpStatus, errorCode: string, message: string)`.
- [x] Implementar `reply.error(HttpError.X(...))` como caminho oficial para encerrar controller com erro esperado.
- [x] Garantir que cada construtor oficial carregue status code e `errorCode` padrão embutidos.
- [x] Validar `errorCode` literal em compile-time com a regra `^[a-z][a-z0-9_]*$`.
- [x] Publicar diagnóstico `http-invalid-error-code` com range no literal e `help:` quando houver sugestão objetiva.
- [x] Adicionar hover, completion e validação no LSP/VS Code para `HttpError`, seus construtores e o parâmetro `errorCode`.
- [x] Padronizar JSON de erro com `statusCode`, `error` e `message`.
- [x] Garantir que erro inesperado vire 500 sem vazar detalhes internos.
- [x] Garantir que falhas de Validator Decorations continuem virando 400 em contexto HTTP.
- [x] Definir política de log interno para erro 500 sem poluir stdout.
- [x] Adicionar testes para `HttpError`, `HttpError.custom`, `reply.error`, `errorCode` inválido, erro inesperado e validação HTTP.

### Fase 7 — `rsts new --api`

- [x] Gerar estrutura `routes/`, `controllers/`, `services/`, `repositories/`, `models/` e `schemas/`.
- [x] Gerar `rsts-lint.json` com regras de arquitetura recomendadas.
- [x] Gerar exemplo funcional com rota GET.
- [x] Gerar exemplo funcional com rota POST.
- [x] Gerar schemas com Validator Decorations.
- [x] Gerar controller usando a API oficial de resposta definida nas fases anteriores.
- [x] Gerar service sem dependência de `reply`.
- [x] Gerar repository como placeholder seguro, sem fingir integração real com banco se ela ainda não existir.
- [x] Atualizar testes do comando `rsts new --api`.

### Fase 8 — Regras de arquitetura no `rsts-lint`

- [ ] Implementar `repository-only-db-access`. Item pendente pelo motivo de ainda não existir API oficial de banco para identificar acesso real a banco sem heurística frágil.
- [ ] Implementar `controller-no-db-access`. Item pendente pelo motivo de ainda não existir API oficial de banco para distinguir acesso direto a banco de chamadas legítimas a repository.
- [x] Implementar `route-no-business-logic`.
- [x] Implementar `controller-no-try-catch`.
- [x] Implementar `service-no-reply`.
- [x] Implementar `repository-no-http-error`.
- [ ] Implementar `controller-must-send-response` quando não estiver coberto pelo checker. Item pendente pelo motivo de o checker já cobrir handlers HTTP tipados, mas ainda faltar decidir se o lint deve apenas espelhar esse diagnóstico ou cobrir convenções adicionais de arquivos em `controllers/`.
- [x] Implementar `http-no-raw-status-code`.
- [x] Implementar `api-no-verb-in-path`.
- [x] Implementar `api-prefer-resource-nouns`.
- [x] Implementar `api-prefer-plural-resources`.
- [x] Implementar `no-layer-skip`.
- [x] Implementar `no-upward-imports`.
- [ ] Garantir que todas as regras tenham códigos estáveis, mensagens em inglês e testes. Item pendente pelo motivo de a Fase 8 ainda ter regras REST/status/DB sem implementação.

### Fase 9 — Repository, banco e erros de persistência

- [ ] Definir API oficial de banco antes de exigir regras fortes sobre repositories.
- [ ] Implementar `DatabaseError` somente depois de existir uma integração mínima de banco ou contrato oficial de repository.
- [ ] Definir helpers de decode de rows para modelos rsts.
- [ ] Garantir normalização para `T`, `T?` ou `throw DatabaseError`.
- [ ] Impedir vazamento de payload bruto do banco por lint inicialmente.
- [ ] Mapear constraint violation, timeout, conexão, decode inválido e contagem inesperada de linhas.
- [ ] Documentar que service transforma erro técnico em significado HTTP de negócio.

### Fase 10 — Documentação, exemplos e DX

- [x] Atualizar README com a nova API HTTP declarativa.
- [x] Remover ou substituir a documentação do modelo antigo `HttpRequest`/`HttpResponse`.
- [x] Criar exemplo executável em `../hello-rsts` para API HTTP com schemas.
- [x] Garantir que o exemplo seja autoverificável onde isso for aplicável.
- [x] Atualizar snippets, completion e hover da extensão VS Code.
- [x] Atualizar documentação dos diagnósticos novos.
- [x] Validar que mensagens de erro, warnings e helps estão em inglês.

### Fase 11 — OpenAPI e Swagger UI

- [ ] Gerar schemas OpenAPI a partir de interfaces usadas em rotas. Item adiado pelo motivo de OpenAPI/Swagger ter roadmap próprio e ser retomado depois que esse roadmap estiver pronto.
- [ ] Gerar parâmetros OpenAPI a partir de `params` e `query`. Item adiado pelo motivo de OpenAPI/Swagger ter roadmap próprio e ser retomado depois que esse roadmap estiver pronto.
- [ ] Gerar request body OpenAPI a partir de `body`. Item adiado pelo motivo de OpenAPI/Swagger ter roadmap próprio e ser retomado depois que esse roadmap estiver pronto.
- [ ] Inferir status de sucesso a partir de `reply.status(HttpStatus.X).send(...)`. Item adiado pelo motivo de OpenAPI/Swagger ter roadmap próprio e ser retomado depois que esse roadmap estiver pronto.
- [ ] Gerar respostas de erro padrão 400, 401, 403, 404, 409, 422 e 500 quando aplicável. Item adiado pelo motivo de OpenAPI/Swagger ter roadmap próprio e ser retomado depois que esse roadmap estiver pronto.
- [ ] Gerar Swagger UI somente depois do contrato OpenAPI estar estável. Item adiado pelo motivo de OpenAPI/Swagger ter roadmap próprio e ser retomado depois que esse roadmap estiver pronto.
- [ ] Garantir que OpenAPI não bloqueie a evolução inicial da API HTTP. Item adiado pelo motivo de OpenAPI/Swagger ter roadmap próprio e ser retomado depois que esse roadmap estiver pronto.

### Fase 12 — Recursos avançados para backlog posterior

- [ ] Avaliar `fetch` nativo depois que async, erros e runtime HTTP estiverem estáveis.
- [ ] Avaliar rate limit global e por rota depois da API declarativa de rotas estar estável.
- [ ] Avaliar cache por rota depois de existir contrato claro de resposta e headers.
- [ ] Avaliar Redis somente depois de existir política de cache, invalidação e serialização. Item adiado pelo motivo de Redis ter roadmap próprio e ser retomado quando esse roadmap entrar em implementação.
- [ ] Evitar configurar Axum/Tokio diretamente no `rsts.json`; configurações futuras devem ser semânticas da rsts, não do backend interno.

### Checks globais antes de marcar qualquer fase como concluída

- [ ] A fase tem testes automatizados cobrindo sucesso e falha.
- [ ] A fase tem diagnósticos com código estável, mensagem em inglês e range preciso quando houver erro novo.
- [ ] A fase não quebra exemplos existentes sem uma decisão explícita de migração.
- [ ] A fase atualiza README quando altera API pública, CLI, runtime, biblioteca padrão ou fluxo de uso.
- [ ] A fase atualiza LSP/VS Code quando altera sintaxe, tipos, completions, hovers ou diagnósticos.
- [ ] A fase atualiza ou adiciona exemplo executável em `../hello-rsts` quando altera superfície da linguagem ou runtime.
- [ ] A fase passa em `cargo fmt --all -- --check`.
- [ ] A fase passa em `cargo test --workspace`.
- [ ] A fase passa em `cargo check --workspace --all-targets`.

---

## Estado atual e pendências de implementação (HTTP)

Complemento com o que já existe e o que falta na superfície HTTP, consolidando as decisões de design tomadas. O detalhamento em fases do `preHandler`/`config` vive em `__roadmap__/http-prehandler-config.md`; aqui fica o panorama.

### Já implementado

- Validator Decoration `@statusCode` (range HTTP 100–599) para campos numéricos de status.
- `config` tipado por rota (contrato + diagnósticos): `config.bodyLimit` (string `bytesize`, ex.: `"5mb"`/`"512kib"`/`"off"`; MB=SI/MiB=IEC) já é **efetivo em runtime** por rota (excesso → `413`, default 2 MB); `config.rateLimit` (`max` inteiro + `timeWindow` string) é **validado mas ainda não efetivo**.
- Formato das strings validado em tempo de compilação: `bodyLimit` (via `bytesize`) e `timeWindow` (parser de duração hand-roll: `"10s"`/`"1m"`/`"500ms"`/`"10 seconds"`), com diagnósticos `http-config-invalid-body-limit` e `http-config-invalid-time-window`.
- Runtime do `preHandler` (executor da cadeia + FFI): `HttpPreHandler = fn(*const HttpRequest, *mut HttpResponse) -> i32` (`1` aborta/`0` passa); `invoke` roda a cadeia antes do handler e o primeiro que aborta short-circuita via `finalize_response` (escritor único). Testado.

### `preHandler` — falta o checker (4b) e o codegen do wrapper (4c)

Design final fechado (modelo de retorno, sem `null`):

- Assinatura: `preHandler: [(request: HttpRequest, reply) => HttpResponse | true]`.
- `return true` → passou pelo preHandler (segue pro router). `return reply.status(X).send(Y)` (um `HttpResponse`) → aborta com a resposta do dev. `return false` (ou qualquer coisa fora de `HttpResponse | true`) → erro nos três lugares (terminal, compilador, editor).
- `return` é **obrigatório** por construção: o tipo `HttpResponse | true` exige valor em todo caminho (`E0310`/`E0069`), então `reply.send()` sem `return` não compila. É o comportamento desejado (diferente do controller, onde `return` é opcional).
- Quem envia é sempre o **runtime** (escritor único); o preHandler não envia na hora, só retorna o valor pro router.
- Falta: (4b) aceitar/validar o slot `preHandler` como array de `(HttpRequest, reply) => HttpResponse | true` (1º corte: referência de função nomeada; arrows inline e closures de fábrica como `verifyRoles([Roles.ADMIN])` vêm depois); (4c) gerar por preHandler um wrapper que discrimina a união do retorno (`HttpResponse` → escreve no slot + `1`; `true` → `0`) e montar o array global.

### Adaptação do `reply` no `preHandler`

- No **controller** o `reply.status(X).send(Y)` **envia** (efeito colateral) e a expressão `.send()` é `void`; o `return` é opcional. Fica **como está** (sem refatoração).
- No **preHandler** o `.send()` precisa **devolver um `HttpResponse`** para o `return reply...send()` entregar ao router. É a única adaptação da cadeia existente (`setCookie`/`clearCookie`/`status`/`send`); o resto reusa o que já existe.

### Headers de resposta — NÃO implementado

- Hoje a resposta só envia: **status** (`.status`), **body** (`.send`) e **cookies** (`.setCookie`/`.clearCookie` → headers `set-cookie`). O `content-type` é fixo (`application/json; charset=utf-8`).
- **Falta uma API de headers de resposta arbitrários** (ex.: `reply.header("X-Request-Id", id)`, `Cache-Control`, `Strict-Transport-Security`, etc.). Enquanto não existir, o dev não consegue setar headers customizados na resposta.
- Ao implementar: validar/rejeitar `\r\n` no valor (CRLF injection) — ver `__roadmap__/security.md`.
- Depende disso o `postHandler`/`onResponse` (pós-resposta), hoje descartado justamente por falta de headers configuráveis.

### Cookies — ideias futuras

- `reply.setCookies([...])` — definir vários cookies de uma vez (hoje só `setCookie` unitário).
- `reply.clearCookies()` — apagar todos os cookies de uma vez (hoje só `clearCookie(name)` unitário).

### `rateLimit` efetivo (Fase 5) — NÃO implementado

- **Default no `rsts.json`** com o valor da API inteira (ou `"off"`), sobrescrevível por endpoint em `config.rateLimit`.
- Limitador por janela (`max` por `timeWindow`), estado concorrente por chave (IP/rota) seguro sob requests paralelos; estouro → `429`.
- **Ordem (segurança)**: `rateLimit` roda **antes** da leitura do corpo (`to_bytes`), **não** como `preHandler` — senão um cliente sob limite ainda bufferiza o corpo antes do `429` (amplificação de DoS, pior com `bodyLimit: "off"`). É uma checagem dedicada no início do `invoke`.

### Upload de corpo binário — NÃO implementado

- Hoje o corpo do request é entregue ao handler como texto (`CString`); bytes nulos quebram uploads binários. Suportar corpo binário (`Uint8Array`/`ArrayBuffer` ou stream) com limite configurável (default 2 MB). Ver `ROADMAP.md`.

### Bugs conhecidos a corrigir

- **`pre_handlers_len` como `i64` no FFI de rota**: o codegen passa o comprimento como `i64`, o padrão do codebase usa `usize`. ABI-safe em 64-bit; trocar por inteiro pointer-sized por consistência.
- **Narrowing ao comparar campo de `HttpRequest` com `===`**: `request.cookies === "{}"` num guard falha no codegen (`discriminant narrowing requires a union value, found HttpRequest`). Afeta guards reais que inspecionam o request.
- **Range impreciso no `E0308` de retorno em união**: `return X` que não bate com o tipo de retorno em união ancora no primeiro `return` da função, não no ofensor.
- **Coerção de tipo literal no `return` com alias via `check_program` cru**: `type Pass = false; ... : T | Pass ... return false` só resolve no pipeline completo (`analyze`/`rsts build`); o `check_program` direto não resolve o alias na coerção (a forma inline `T | false` funciona nos dois). O fix de coerção de literal no `return` já foi feito para a forma inline.

### Decisões registradas

- **Controller mantém `return` opcional** (modelo void que envia via `reply`); não será forçado o `return` no controller.
- **preHandler força `return`** (via tipo `HttpResponse | true`), padronizando `(request, reply)` como parâmetros nos dois, mas com modelos diferentes (controller envia; preHandler retorna).
- Sem `null` em nenhum ponto da API (o rsts não tem `null` como valor).
