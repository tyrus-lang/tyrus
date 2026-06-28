# Implementação do `rsts generate crud`

## Visão geral

O comando `rsts generate crud` será um gerador oficial de CRUD para projetos API da linguagem rsts.

A proposta é ser simples, opinativa e baseada em convenções:

```bash
rsts generate crud User
```

O comando só funciona se existir o model em:

```text
src/models/user.rsts
```

Dentro desse arquivo precisa existir uma interface exportada com o mesmo nome informado no comando:

```rsts
export interface User {
    id: i64;

    @unique()
    email: string;

    @secret()
    password: string;

    name: string;

    createdAt: DateTime;
    updatedAt: DateTime;
}
```

Se o arquivo não existir, o comando deve falhar com uma mensagem clara.

---

## Objetivos

- Gerar CRUD completo a partir de uma interface existente.
- Usar `src/models/user.rsts` como fonte da verdade.
- Ler propriedades, tipos e decorations da interface.
- Usar `@secret()` para excluir campos de responses.
- Usar `@unique()` para gerar validação de conflito.
- Detectar automaticamente `id` ou `_id` como primary key.
- Detectar automaticamente `createdAt` e `updatedAt` como timestamps.
- Gerar arquivos em minúsculo nas pastas oficiais.
- Gerar código seguindo a arquitetura oficial da rsts API.
- Integrar com `schemas`, `repositories`, `services`, `controllers` e `routes`.
- Usar `reply.status(HttpStatus.X).send(...)` nos controllers.
- Usar `throw HttpError.*` nos services.
- Repositories normalizam banco para `T`, `T?` ou `throw DatabaseError`.

---

## Comando

```bash
rsts generate crud User
```

O nome informado deve ser o nome da interface.

O comando procura:

```text
src/models/user.rsts
```

E espera encontrar:

```rsts
export interface User {
    ...
}
```

---

## Erro quando model não existe

Se o arquivo não existir:

```text
error[generate-model-not-found]: model `User` not found

expected path:
src/models/user.rsts
```

Se o arquivo existir, mas não tiver a interface esperada:

```text
error[generate-interface-not-found]: interface `User` not found

expected:
export interface User { ... }

file:
src/models/user.rsts
```

---

## Estrutura gerada

Para:

```bash
rsts generate crud User
```

Gerar:

```text
src/schemas/user.rsts
src/repositories/user.rsts
src/services/user.rsts
src/controllers/user.rsts
src/routes/user.rsts
```

O arquivo de model já deve existir:

```text
src/models/user.rsts
```

---

## Convenções

### Nome da interface

```rsts
User
```

### Nome dos arquivos gerados

```text
user.rsts
```

### Nome das funções

```rsts
getUsers
getUser
createUser
updateUser
deleteUser

getUsersService
getUserService
createUserService
updateUserService
deleteUserService

findMany
findById
create
update
deleteById
```

### Nome das rotas

```text
GET    /users
GET    /users/:id
POST   /users
PUT    /users/:id
DELETE /users/:id
```

Pluralização inicial:

```text
User -> users
Product -> products
Category -> categories
```

Fase inicial pode usar plural simples `name + "s"` e permitir ajuste manual depois.

---

## Model de entrada

Exemplo:

```rsts
export interface User {
    id: i64;

    @unique()
    @email()
    email: string;

    @secret()
    password: string;

    @minLength(3)
    name: string;

    createdAt: DateTime;
    updatedAt: DateTime;
}
```

O gerador entende:

```text
id ou _id      → primary key
@unique        → campo único
@secret        → campo não retorna em response
createdAt      → timestamp automático
updatedAt      → timestamp automático
validators     → copiados para schemas de entrada quando fizer sentido
```

---

## Primary key

Detectar automaticamente:

```text
id
_id
```

Prioridade:

```text
1. id
2. _id
```

Se nenhum existir:

```text
error[generate-primary-key-not-found]: model `User` must have `id` or `_id`
```

Exemplo válido:

```rsts
export interface User {
    id: i64;
    name: string;
}
```

Exemplo válido:

```rsts
export interface User {
    _id: string;
    name: string;
}
```

---

## Campos automáticos

Detectar automaticamente:

```text
createdAt
updatedAt
```

Esses campos:

- entram no `UserResponse`;
- não entram no `CreateUserBody`;
- não entram no `UpdateUserBody`;
- são definidos pelo banco/repository;
- podem ser retornados ao usuário se não forem `@secret`.

Exemplo:

```rsts
createdAt: DateTime;
updatedAt: DateTime;
```

---

## `@secret()`

`@secret()` é uma metadata decoration.

Ela não valida valor. Ela informa que o campo é sensível.

Exemplo:

```rsts
@secret()
password: string;
```

Efeitos:

- não entra em `UserResponse`;
- não entra em listagem;
- não entra em OpenAPI de response;
- não deve aparecer em logs;
- pode entrar em `CreateUserBody`;
- pode entrar em `UpdateUserBody`, se for editável.

Exemplo:

```rsts
export interface UserResponse {
    id: i64;
    email: string;
    name: string;
    createdAt: DateTime;
    updatedAt: DateTime;
}
```

Sem:

```rsts
password: string;
```

---

## `@unique()`

`@unique()` indica campo único.

Exemplo:

```rsts
@unique()
email: string;
```

Efeitos no CRUD gerado:

- repository gera `findByEmail`;
- service de create verifica conflito;
- service de update verifica conflito ignorando o próprio registro;
- OpenAPI pode marcar o campo como único via extensão;
- migrations/ORM futuro podem criar índice único.

---

## Validator Decorations

Validators do model devem ser reutilizados nos schemas de entrada.

Exemplo model:

```rsts
export interface User {
    id: i64;

    @email()
    @unique()
    email: string;

    @secret()
    @minLength(8)
    password: string;

    @minLength(3)
    name: string;

    createdAt: DateTime;
    updatedAt: DateTime;
}
```

Gerar `CreateUserBody`:

```rsts
export interface CreateUserBody {
    @email()
    email: string;

    @minLength(8)
    password: string;

    @minLength(3)
    name: string;
}
```

Observação:

`@unique()` não deve ser copiado como validação simples para o body. Ele vira regra no service/repository.

`@secret()` pode ser mantido no schema para indicar sensibilidade, mas não é validator.

---

## Schemas gerados

### `src/schemas/user.rsts`

```rsts
export interface GetUserParams {
    @positive()
    id: i64;
}

export interface CreateUserBody {
    @email()
    email: string;

    @minLength(8)
    password: string;

    @minLength(3)
    name: string;
}

export interface UpdateUserBody {
    @email()
    email?: string;

    @minLength(8)
    password?: string;

    @minLength(3)
    name?: string;
}

export interface UserResponse {
    id: i64;
    email: string;
    name: string;
    createdAt: DateTime;
    updatedAt: DateTime;
}
```

Regras:

- primary key não entra em create/update body;
- `createdAt` e `updatedAt` não entram em create/update body;
- campos `@secret()` não entram em response;
- campos obrigatórios do model entram obrigatórios no create;
- campos editáveis entram opcionais no update;
- validators compatíveis são copiados para create/update.

---

## Repository gerado

### `src/repositories/user.rsts`

Funções sugeridas:

```rsts
export const findMany = async (): Promise<User[]> => {
    try {
        const users: User[] = await sql`
            SELECT *
            FROM users
        `;

        return users;
    } catch (error) {
        throw DatabaseError.QueryFailed("Failed to list users");
    }
};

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
            INSERT INTO users (email, password, name)
            VALUES (${body.email}, ${body.password}, ${body.name})
            RETURNING *
        `;

        return user;
    } catch (error) {
        throw DatabaseError.QueryFailed("Failed to create user");
    }
};

export const update = async (
    id: i64,
    body: UpdateUserBody
): Promise<User> => {
    try {
        const user: User = await sql`
            UPDATE users
            SET ...
            WHERE id = ${id}
            RETURNING *
        `;

        return user;
    } catch (error) {
        throw DatabaseError.QueryFailed("Failed to update user");
    }
};

export const deleteById = async (
    id: i64
): Promise<void> => {
    try {
        await sql`
            DELETE FROM users
            WHERE id = ${id}
        `;
    } catch (error) {
        throw DatabaseError.QueryFailed("Failed to delete user");
    }
};
```

Observação:

Se o SQL tipado ainda não estiver implementado, o gerador pode criar placeholders seguros para o usuário completar.

---

## Service gerado

### `src/services/user.rsts`

Regras:

- service retorna dados no sucesso;
- service lança `HttpError` no erro;
- service trata `null` vindo do repository;
- service transforma `DatabaseError` em `HttpError.InternalServerError`;
- service trata `@unique()` como conflito.

Exemplo:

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

Create com `@unique()`:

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

---

## Controller gerado

### `src/controllers/user.rsts`

```rsts
export const getUsers = async (
    reply: HttpReply<UserResponse[]>
) => {
    const users = await getUsersService();

    reply.status(HttpStatus.Ok).send(users);
};

export const getUser = async (
    params: GetUserParams,
    reply: HttpReply<UserResponse>
) => {
    const user = await getUserService(params.id);

    reply.status(HttpStatus.Ok).send({
        id: user.id,
        email: user.email,
        name: user.name,
        createdAt: user.createdAt,
        updatedAt: user.updatedAt,
    });
};

export const createUser = async (
    body: CreateUserBody,
    reply: HttpReply<UserResponse>
) => {
    const user = await createUserService(body);

    reply.status(HttpStatus.Created).send({
        id: user.id,
        email: user.email,
        name: user.name,
        createdAt: user.createdAt,
        updatedAt: user.updatedAt,
    });
};

export const updateUser = async (
    params: GetUserParams,
    body: UpdateUserBody,
    reply: HttpReply<UserResponse>
) => {
    const user = await updateUserService(params.id, body);

    reply.status(HttpStatus.Ok).send({
        id: user.id,
        email: user.email,
        name: user.name,
        createdAt: user.createdAt,
        updatedAt: user.updatedAt,
    });
};

export const deleteUser = async (
    params: GetUserParams,
    reply: HttpReply<void>
) => {
    await deleteUserService(params.id);

    reply.status(HttpStatus.NoContent).send();
};
```

---

## Routes gerado

### `src/routes/user.rsts`

```rsts
router.get("/users", {
    response: UserResponse[],
    handler: getUsers,
});

router.get("/users/:id", {
    params: GetUserParams,
    response: UserResponse,
    handler: getUser,
});

router.post("/users", {
    body: CreateUserBody,
    response: UserResponse,
    handler: createUser,
});

router.put("/users/:id", {
    params: GetUserParams,
    body: UpdateUserBody,
    response: UserResponse,
    handler: updateUser,
});

router.delete("/users/:id", {
    params: GetUserParams,
    response: void,
    handler: deleteUser,
});
```

---

## OpenAPI automático

As rotas geradas alimentam automaticamente:

```text
/docs
/openapi.json
```

Com:

- paths;
- methods;
- params;
- bodies;
- responses;
- validators;
- status codes;
- campos secretos omitidos em responses.

---

## Arquivos existentes

Se algum arquivo já existir, o comando não deve sobrescrever sem confirmação.

Comportamento recomendado:

```text
error[generate-file-already-exists]: file already exists

file:
src/controllers/user.rsts

help:
use --force to overwrite
```

Com `--force`:

```bash
rsts generate crud User --force
```

Sobrescreve arquivos gerados.

Fase futura:

```bash
rsts generate crud User --dry-run
```

Mostra o que seria criado.

---

## Lint e arquitetura

O código gerado deve respeitar:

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

## Diagnósticos

### Model não encontrado

```text
error[generate-model-not-found]: model `User` not found

expected path:
src/models/user.rsts
```

### Interface não encontrada

```text
error[generate-interface-not-found]: interface `User` not found

expected:
export interface User { ... }

file:
src/models/user.rsts
```

### Primary key não encontrada

```text
error[generate-primary-key-not-found]: model `User` must have `id` or `_id`
```

### Arquivo já existe

```text
error[generate-file-already-exists]: file already exists

file:
src/services/user.rsts

help:
use --force to overwrite
```

### Campo sem suporte

```text
warning[generate-unsupported-field]: field `metadata` has unsupported type for automatic CRUD generation

help:
generate the CRUD and adjust this field manually
```

---

## Regras de geração

### Create body

Incluir:

- campos editáveis;
- campos obrigatórios;
- campos `@secret()`, se forem necessários para criação;
- validators compatíveis.

Excluir:

- primary key;
- `createdAt`;
- `updatedAt`;
- campos derivados/computados.

---

### Update body

Incluir:

- campos editáveis como opcionais;
- validators compatíveis;
- campos `@secret()`, se puderem ser atualizados.

Excluir:

- primary key;
- `createdAt`;
- `updatedAt`.

---

### Response

Incluir:

- primary key;
- campos públicos;
- `createdAt`;
- `updatedAt`.

Excluir:

- `@secret()`.

---

### Repository

Incluir:

- `findMany`;
- `findById`;
- `create`;
- `update`;
- `deleteById`;
- `findBy<Field>` para cada `@unique()`.

---

### Service

Incluir:

- `getMany`;
- `getById`;
- `create`;
- `update`;
- `delete`;
- validação de `@unique()`;
- tratamento de `null`;
- conversão de erros para `HttpError`.

---

### Controller

Incluir:

- `reply.status(HttpStatus.Ok).send(...)`;
- `reply.status(HttpStatus.Created).send(...)`;
- `reply.status(HttpStatus.NoContent).send()`;
- sem `try/catch`;
- sem acesso ao banco;
- sem regra de negócio.

---

## Roadmap de implementação

### Fase 1 — CLI

- Criar comando `rsts generate crud <Model>`.
- Resolver caminho `src/models/<model>.rsts`.
- Exibir erro se não encontrar.

### Fase 2 — Parser do model

- Carregar AST do model.
- Encontrar `export interface <Model>`.
- Ler propriedades.
- Ler tipos.
- Ler Validator Decorations.
- Ler Metadata Decorations.

### Fase 3 — Análise semântica

- Detectar `id` ou `_id`.
- Detectar `createdAt` e `updatedAt`.
- Detectar `@secret()`.
- Detectar `@unique()`.
- Separar campos públicos, secretos, automáticos e editáveis.

### Fase 4 — Geração de schemas

- Gerar `Create<Model>Body`.
- Gerar `Update<Model>Body`.
- Gerar `Get<Model>Params`.
- Gerar `<Model>Response`.

### Fase 5 — Geração de repository

- Gerar funções CRUD.
- Gerar finders para campos `@unique()`.
- Gerar tratamento de `DatabaseError`.

### Fase 6 — Geração de service

- Gerar serviços.
- Tratar `null`.
- Tratar conflitos de `@unique()`.
- Converter erros técnicos em `HttpError`.

### Fase 7 — Geração de controller

- Gerar handlers.
- Usar `reply.status(...).send(...)`.
- Mapear model para response sem campos `@secret()`.

### Fase 8 — Geração de routes

- Gerar endpoints REST.
- Associar schemas.
- Associar handlers.
- Preparar OpenAPI automático.

### Fase 9 — Segurança

- Não sobrescrever arquivos existentes.
- Implementar `--force`.
- Implementar `--dry-run`.

### Fase 10 — DX

- Mensagens de erro com `help:`.
- Mostrar arquivos criados.
- Integrar com LSP futuramente.
- Gerar imports automaticamente.

---

## Exemplo de saída do comando

```text
Generated CRUD for User

created:
- src/schemas/user.rsts
- src/repositories/user.rsts
- src/services/user.rsts
- src/controllers/user.rsts
- src/routes/user.rsts

model:
- src/models/user.rsts

primary key:
- id

unique fields:
- email

secret fields:
- password

automatic fields:
- createdAt
- updatedAt
```

---

## Decisões finais

- `generate crud` só funciona se o model já existir.
- Caminho obrigatório: `src/models/user.rsts`.
- Arquivos gerados devem ser minúsculos.
- Interface é a fonte da verdade.
- `id` ou `_id` são primary key automáticos.
- `createdAt` e `updatedAt` são timestamps automáticos.
- `@secret()` remove campo de responses, logs e docs.
- `@unique()` gera regras de conflito e finders.
- Validator Decorations são reutilizadas nos schemas.
- O gerador segue a arquitetura oficial API da rsts.
