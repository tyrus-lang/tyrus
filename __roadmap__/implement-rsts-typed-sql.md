# Implementação de SQL tipado e otimizado em tempo de compilação na rsts

## Visão geral

A rsts pode oferecer SQL nativo tipado em tempo de compilação, com foco em segurança, ergonomia e performance.

A ideia central é:

```rsts
const user: UserSummary = sql`
    SELECT *
    FROM users
    WHERE id = ${id}
`;
```

O usuário escreve uma consulta simples, mas o compilador usa a interface de destino para validar e otimizar a query.

Se `UserSummary` tiver apenas:

```rsts
interface UserSummary {
    id: i64;
    name: string;
}
```

então o compilador pode reescrever:

```sql
SELECT *
FROM users
```

para:

```sql
SELECT id, name
FROM users
```

Assim, o usuário tem a praticidade de `SELECT *`, mas o banco recebe uma query otimizada e segura.

---

## Objetivos

- Exigir interface/tipo explícito em toda query SQL.
- Validar SQL em tempo de compilação.
- Validar parâmetros interpolados.
- Validar se o resultado da query satisfaz a interface de destino.
- Reescrever `SELECT *` para selecionar somente as colunas exigidas pela interface.
- Evitar SQL Injection usando prepared statements obrigatórios.
- Gerar autocomplete SQL no LSP.
- Detectar colunas ambíguas em `JOIN`.
- Permitir `SELECT *` em casos simples, sem sacrificar segurança ou performance.
- Evitar retornar dados extras do banco quando a interface exige apenas uma projeção.
- Integrar com schema introspection.
- Integrar com `rsts-lint`.
- Integrar com migrations futuramente.

---

## Princípio de design

A regra principal da rsts deve ser:

> Toda query SQL precisa declarar explicitamente o tipo de destino.

Permitido:

```rsts
const user: User = sql`
    SELECT *
    FROM users
`;
```

Permitido:

```rsts
const user: UserSummary = sql`
    SELECT *
    FROM users
`;
```

Proibido:

```rsts
const user = sql`
    SELECT *
    FROM users
`;
```

Erro:

```text
error[sql-missing-result-type]: SQL query requires an explicit result type

help: add a destination type:
const user: User = sql`...`;
```

Motivo: a interface de destino é usada como contrato de validação e também como base para otimizar `SELECT *`.

---

## Caso de uso 1 — entidade completa

Schema:

```text
users
- id: i64
- name: string
- email: string
- age: i32
- created_at: DateTime
```

Interface:

```rsts
interface User {
    id: i64;
    name: string;
    email: string;
    age: i32;
    createdAt: DateTime;
}
```

Query:

```rsts
const user: User = sql`
    SELECT *
    FROM users
    WHERE id = ${id}
`;
```

O compilador reescreve:

```sql
SELECT id, name, email, age, created_at
FROM users
WHERE id = ?
```

A query continua retornando todos os campos da interface `User`.

---

## Caso de uso 2 — projeção parcial com `SELECT *`

Interface:

```rsts
interface UserSummary {
    id: i64;
    name: string;
}
```

Query escrita pelo usuário:

```rsts
const user: UserSummary = sql`
    SELECT *
    FROM users
    WHERE id = ${id}
`;
```

Query gerada pelo compilador:

```sql
SELECT id, name
FROM users
WHERE id = ?
```

Benefícios:

- O usuário escreve menos.
- O banco não retorna colunas desnecessárias.
- Campos sensíveis não saem do banco.
- O tipo final é exatamente `UserSummary`.
- Não precisa de `@secret` para evitar vazamento nesse caso.

---

## Caso de uso 3 — projeção parcial explícita

Interface:

```rsts
interface UserSummary {
    id: i64;
    name: string;
}
```

Query:

```rsts
const user: UserSummary = sql`
    SELECT id, name
    FROM users
    WHERE id = ${id}
`;
```

O compilador valida:

- `id` existe em `users`;
- `name` existe em `users`;
- tipos são compatíveis com `UserSummary`;
- todos os campos de `UserSummary` foram retornados.

---

## Caso de uso 4 — campo faltando

Interface:

```rsts
interface UserSummary {
    id: i64;
    name: string;
    email: string;
}
```

Query:

```rsts
const user: UserSummary = sql`
    SELECT id, name
    FROM users
`;
```

Erro:

```text
error[sql-missing-column]: query result does not satisfy `UserSummary`

missing field:
- email: string
```

---

## Caso de uso 5 — campo extra em query explícita

Interface:

```rsts
interface UserSummary {
    id: i64;
    name: string;
}
```

Query:

```rsts
const user: UserSummary = sql`
    SELECT id, name, email
    FROM users
`;
```

Duas opções possíveis:

### Opção A — permitir com warning

```text
warning[sql-extra-column]: query returns column `email`, but `UserSummary` does not use it
```

### Opção B — erro em modo strict

```text
error[sql-extra-column]: query returns column `email`, but destination type does not contain it
```

Recomendação inicial:

```text
warning
```

E permitir o `rsts-lint` elevar para `error`.

---

## Caso de uso 6 — tipo incompatível

Schema:

```text
users.age: i32
```

Interface:

```rsts
interface UserAge {
    age: string;
}
```

Query:

```rsts
const user: UserAge = sql`
    SELECT age
    FROM users
`;
```

Erro:

```text
error[sql-type-mismatch]: column `age` has type `i32`, but `UserAge.age` expects `string`
```

---

## Caso de uso 7 — coluna inexistente

Query:

```rsts
const user: UserSummary = sql`
    SELECT id, naem
    FROM users
`;
```

Erro:

```text
error[sql-unknown-column]: column `naem` does not exist in table `users`

help: did you mean `name`?
```

---

## Caso de uso 8 — JOIN com mapeamento automático

Schema:

```text
users
- id: i64
- name: string

posts
- id: i64
- user_id: i64
- title: string
```

Interface:

```rsts
interface UserPost {
    name: string;
    title: string;
}
```

Query escrita:

```rsts
const result: UserPost = sql`
    SELECT *
    FROM users u
    JOIN posts p ON p.user_id = u.id
`;
```

O compilador vê que:

- `name` existe apenas em `users`;
- `title` existe apenas em `posts`.

Query gerada:

```sql
SELECT u.name, p.title
FROM users u
JOIN posts p ON p.user_id = u.id
```

Isso é seguro porque cada propriedade da interface possui mapeamento único.

---

## Caso de uso 9 — JOIN com coluna ambígua

Interface:

```rsts
interface UserPost {
    id: i64;
    title: string;
}
```

Query:

```rsts
const result: UserPost = sql`
    SELECT *
    FROM users u
    JOIN posts p ON p.user_id = u.id
`;
```

Problema:

```text
users.id
posts.id
```

Ambas as tabelas possuem `id`.

Erro:

```text
error[sql-ambiguous-column]: property `id` is ambiguous

Candidates:
- u.id from table `users`
- p.id from table `posts`

help: select the column explicitly with an alias:
SELECT u.id AS id, p.title
```

---

## Caso de uso 10 — JOIN com alias para resolver ambiguidade

Interface:

```rsts
interface UserPost {
    userId: i64;
    postId: i64;
    title: string;
}
```

Query:

```rsts
const result: UserPost = sql`
    SELECT
        u.id AS userId,
        p.id AS postId,
        p.title
    FROM users u
    JOIN posts p ON p.user_id = u.id
`;
```

O compilador valida:

- `userId` vem de `u.id`;
- `postId` vem de `p.id`;
- `title` vem de `p.title`;
- todos os tipos são compatíveis.

---

## Caso de uso 11 — JOIN com inferência parcial segura

Interface:

```rsts
interface UserPost {
    name: string;
    title: string;
}
```

Query:

```rsts
const result: UserPost = sql`
    SELECT *
    FROM users u
    JOIN posts p ON p.user_id = u.id
`;
```

Como `name` e `title` são únicos no conjunto de tabelas, o compilador pode expandir automaticamente.

Mas se qualquer campo for ambíguo, a query inteira deve falhar até o usuário resolver explicitamente.

Regra:

> Em `JOIN`, `SELECT *` só pode ser reescrito automaticamente quando todas as propriedades da interface têm origem única.

---

## Caso de uso 12 — alias de coluna diferente da propriedade

Interface:

```rsts
interface UserSummary {
    id: i64;
    fullName: string;
}
```

Schema:

```text
users.name: string
```

Query:

```rsts
const user: UserSummary = sql`
    SELECT id, name AS fullName
    FROM users
`;
```

Permitido.

Sem alias:

```rsts
const user: UserSummary = sql`
    SELECT *
    FROM users
`;
```

Erro:

```text
error[sql-missing-column]: query result does not satisfy `UserSummary`

missing field:
- fullName

note: table `users` has column `name`

help: use an alias:
SELECT name AS fullName
```

---

## Caso de uso 13 — parâmetros interpolados

```rsts
const id: i64 = 10;

const user: User = sql`
    SELECT *
    FROM users
    WHERE id = ${id}
`;
```

O compilador gera prepared statement:

```sql
SELECT id, name, email, age, created_at
FROM users
WHERE id = ?
```

E valores:

```text
[id]
```

Nunca deve concatenar o valor diretamente na string SQL.

---

## Caso de uso 14 — parâmetro com tipo incompatível

Schema:

```text
users.id: i64
```

Código:

```rsts
const id: string = "10";

const user: User = sql`
    SELECT *
    FROM users
    WHERE id = ${id}
`;
```

Erro:

```text
error[sql-parameter-type-mismatch]: parameter for `users.id` expects `i64`, found `string`
```

---

## Caso de uso 15 — SQL Injection bloqueado

Proibir:

```rsts
const query: string = "SELECT * FROM users WHERE name = " + name;
```

Se essa string for passada para executor SQL:

```rsts
db.query(query);
```

Emitir erro ou warning forte:

```text
error[sql-dynamic-query]: dynamic SQL strings are not allowed by default

help: use the `sql` template:
sql`SELECT * FROM users WHERE name = ${name}`
```

---

## Caso de uso 16 — identificadores dinâmicos

Não permitir:

```rsts
const table: string = "users";

const result: User = sql`
    SELECT *
    FROM ${table}
`;
```

Erro:

```text
error[sql-dynamic-identifier]: dynamic SQL identifiers are not allowed in interpolation
```

Se um dia for necessário, criar API explícita:

```rsts
sql.ident(table)
```

Mas deve exigir whitelist:

```rsts
const table = sql.ident(tableName, ["users", "admins"]);
```

---

## Caso de uso 17 — agregações

Interface:

```rsts
interface UserCount {
    total: i64;
}
```

Query:

```rsts
const result: UserCount = sql`
    SELECT COUNT(*) AS total
    FROM users
`;
```

O compilador precisa saber que:

```text
COUNT(*) → i64
```

Sem alias:

```rsts
const result: UserCount = sql`
    SELECT COUNT(*)
    FROM users
`;
```

Erro:

```text
error[sql-missing-column-alias]: computed expression requires alias to match result interface

help:
SELECT COUNT(*) AS total
```

---

## Caso de uso 18 — expressões computadas

Interface:

```rsts
interface UserLabel {
    label: string;
}
```

Query:

```rsts
const result: UserLabel = sql`
    SELECT name || ' - ' || email AS label
    FROM users
`;
```

Permitido se o analisador SQL conseguir inferir tipo `string`.

Regra:

> Expressões computadas precisam de alias.

---

## Caso de uso 19 — nullable columns

Schema:

```text
users.deleted_at: DateTime?
```

Interface:

```rsts
interface DeletedUser {
    deletedAt: DateTime?;
}
```

Permitido:

```rsts
const user: DeletedUser = sql`
    SELECT deleted_at AS deletedAt
    FROM users
`;
```

Proibido:

```rsts
interface DeletedUser {
    deletedAt: DateTime;
}
```

Erro:

```text
error[sql-nullability-mismatch]: column `deleted_at` may be null, but `DeletedUser.deletedAt` is not optional
```

---

## Caso de uso 20 — WHERE com narrowing de nullability

Schema:

```text
users.deleted_at: DateTime?
```

Query:

```rsts
interface DeletedUser {
    deletedAt: DateTime;
}

const user: DeletedUser = sql`
    SELECT deleted_at AS deletedAt
    FROM users
    WHERE deleted_at IS NOT NULL
`;
```

Pode ser permitido se o analisador SQL reconhecer que `WHERE deleted_at IS NOT NULL` remove nullability.

Fase inicial: deixar para depois.

Fase 1: emitir erro sem narrowing SQL avançado.

Fase futura: suportar narrowing de nullability em SQL.

---

## Segurança

### Prepared statements obrigatórios

Toda interpolação:

```rsts
${value}
```

deve virar parâmetro.

Nunca concatenar diretamente no SQL.

---

### `SELECT *` nunca deve chegar ao banco quando houver interface

Como toda query exige tipo explícito, o compilador deve tentar expandir `*` para os campos da interface.

Exemplo:

```rsts
const user: UserSummary = sql`
    SELECT *
    FROM users
`;
```

Banco recebe:

```sql
SELECT id, name
FROM users
```

Isso evita:

- vazamento de colunas sensíveis;
- tráfego desnecessário;
- logs com dados extras;
- alocação desnecessária;
- dependência acidental de colunas não usadas.

---

### JOIN com ambiguidade deve falhar

O compilador não deve adivinhar entre:

```text
users.id
posts.id
```

Quando houver ambiguidade, pedir seleção explícita.

---

### Campos extras em query explícita

Se o usuário escrever explicitamente uma coluna a mais, a rsts pode:

- avisar com warning;
- descartar no decoder;
- permitir configurar como erro no linter.

O valor extra não deve aparecer no objeto final se não estiver na interface.

---

## Schema introspection

Para validar SQL, o compilador precisa conhecer o schema do banco.

Comando sugerido:

```bash
rsts db introspect
```

Saída possível:

```text
rsts-db-schema.json
```

Exemplo:

```json
{
  "tables": {
    "users": {
      "columns": {
        "id": { "type": "i64", "nullable": false },
        "name": { "type": "string", "nullable": false },
        "email": { "type": "string", "nullable": false },
        "age": { "type": "i32", "nullable": false },
        "created_at": { "type": "DateTime", "nullable": false }
      }
    }
  }
}
```

---

## Configuração no `rsts.json`

Exemplo:

```json
{
  "database": {
    "provider": "postgres",
    "schema": "rsts-db-schema.json",
    "sql": {
      "requireResultType": true,
      "rewriteSelectStar": true,
      "allowDynamicSql": false,
      "allowDynamicIdentifiers": false
    }
  }
}
```

---

## Parser SQL

A rsts precisa de um parser SQL suficiente para:

- `SELECT`;
- `FROM`;
- aliases;
- `JOIN`;
- `WHERE`;
- parâmetros interpolados;
- expressões computadas;
- funções agregadas;
- `AS`;
- `ORDER BY`;
- `LIMIT`;
- `OFFSET`.

Não precisa começar com SQL completo.

Fase inicial pode suportar:

```text
SELECT ... FROM ... WHERE ...
SELECT * FROM table
SELECT columns FROM table
INNER JOIN simples
aliases
COUNT(*) AS name
```

---

## Type checker SQL

Responsabilidades:

- validar tabela existente;
- validar coluna existente;
- resolver aliases;
- validar colunas exigidas pela interface;
- validar tipos;
- validar nullability;
- validar parâmetros;
- detectar ambiguidade;
- expandir `*`;
- gerar query final.

---

## Reescrita de `SELECT *`

### Uma tabela

```rsts
const user: UserSummary = sql`
    SELECT *
    FROM users
`;
```

Interface:

```rsts
interface UserSummary {
    id: i64;
    name: string;
}
```

Reescrita:

```sql
SELECT id, name
FROM users
```

---

### Uma tabela com alias

```rsts
const user: UserSummary = sql`
    SELECT u.*
    FROM users u
`;
```

Reescrita:

```sql
SELECT u.id, u.name
FROM users u
```

---

### Join

```rsts
const result: UserPost = sql`
    SELECT *
    FROM users u
    JOIN posts p ON p.user_id = u.id
`;
```

Interface:

```rsts
interface UserPost {
    name: string;
    title: string;
}
```

Reescrita:

```sql
SELECT u.name, p.title
FROM users u
JOIN posts p ON p.user_id = u.id
```

Se ambíguo, erro.

---

## LSP

O Language Server deve oferecer:

- autocomplete de tabelas;
- autocomplete de colunas;
- diagnóstico de coluna inexistente;
- diagnóstico de tipo incompatível;
- diagnóstico de parâmetro incompatível;
- hover mostrando tipo da coluna;
- hover mostrando query reescrita;
- code action para expandir `SELECT *`;
- code action para adicionar alias;
- code action para criar interface de resultado;
- rename seguro de coluna quando integrado com schema/migrations.

---

## rsts-lint

Regras sugeridas:

```json
{
  "sql-no-dynamic-query": "error",
  "sql-no-dynamic-identifier": "error",
  "sql-extra-column": "warn",
  "sql-select-star-join": "warn",
  "sql-require-alias-for-computed": "error",
  "sql-require-result-type": "error"
}
```

### `sql-select-star-join`

Pode avisar quando `SELECT *` em JOIN depende de resolução automática.

Mas se o compilador conseguir reescrever com segurança, não precisa ser erro.

---

## Runtime

O runtime SQL deve receber:

- query final reescrita;
- parâmetros separados;
- decoder gerado para a interface de destino.

Exemplo:

```text
query: SELECT id, name FROM users WHERE id = ?
params: [id]
decoder: Row -> UserSummary
```

O decoder deve montar somente os campos da interface.

---

## Resultado único vs lista

Definir APIs distintas:

```rsts
const user: User = sql.one`
    SELECT *
    FROM users
    WHERE id = ${id}
`;

const users: User[] = sql.many`
    SELECT *
    FROM users
`;
```

Ou manter `sql` retornando lista por padrão:

```rsts
const users: User[] = sql`
    SELECT *
    FROM users
`;
```

Recomendação:

```rsts
sql.one<T>
sql.many<T>
sql.exec
```

Mas como você quer reduzir escrita, pode ser:

```rsts
const user: User = sql`
    SELECT *
    FROM users
    WHERE id = ${id}
`;

const users: User[] = sql`
    SELECT *
    FROM users
`;
```

O compilador infere se o destino é `User` ou `User[]`.

---

## Comandos

### Introspecção

```bash
rsts db introspect
```

### Validar queries

```bash
rsts db check
```

### Mostrar SQL gerado

```bash
rsts db explain-sql
```

ou:

```bash
rsts check --emit sql
```

Exemplo de saída:

```text
src/users.rsts:10

Original:
SELECT * FROM users WHERE id = ?

Generated:
SELECT id, name FROM users WHERE id = ?
```

---

## Diagnósticos sugeridos

```text
sql-missing-result-type
sql-unknown-table
sql-unknown-column
sql-missing-column
sql-extra-column
sql-type-mismatch
sql-nullability-mismatch
sql-ambiguous-column
sql-dynamic-query
sql-dynamic-identifier
sql-parameter-type-mismatch
sql-missing-column-alias
sql-unsupported-sql-feature
```

---

## Roadmap de implementação

### Fase 1 — Infraestrutura

- Criar tagged template `sql`.
- Exigir tipo de destino explícito.
- Separar texto SQL e parâmetros interpolados.
- Gerar prepared statement.
- Criar diagnósticos básicos.

### Fase 2 — Schema

- Criar `rsts db introspect`.
- Gerar `rsts-db-schema.json`.
- Mapear tipos do banco para tipos rsts.
- Ler schema durante o checker.

### Fase 3 — Parser SQL mínimo

- Suportar `SELECT`.
- Suportar `FROM`.
- Suportar `WHERE`.
- Suportar aliases simples.
- Suportar `SELECT *`.
- Suportar colunas explícitas.

### Fase 4 — Type checker SQL

- Validar tabelas.
- Validar colunas.
- Validar tipos.
- Validar nullability.
- Validar parâmetros.
- Validar interface de destino.

### Fase 5 — Reescrita de `SELECT *`

- Uma tabela.
- Uma tabela com alias.
- JOIN com propriedades únicas.
- Erro em ambiguidade.

### Fase 6 — JOIN

- Resolver aliases de tabela.
- Resolver colunas por tabela.
- Detectar colunas ambíguas.
- Exigir alias em casos ambíguos.

### Fase 7 — Decoders

- Gerar decoder por interface.
- Descartar colunas extras quando existirem.
- Garantir que o objeto final só contenha campos da interface.

### Fase 8 — Agregações e expressões

- `COUNT(*) AS total`.
- `SUM`, `AVG`, `MIN`, `MAX`.
- Expressões computadas com alias obrigatório.

### Fase 9 — LSP

- Autocomplete SQL.
- Hover.
- Diagnostics.
- Code actions.
- Mostrar SQL reescrito.

### Fase 10 — Lint e CI

- Regras `sql-*`.
- Saída JSON.
- Integração com `rsts check`.

---

## Testes positivos

### Entidade completa com `*`

```rsts
const user: User = sql`
    SELECT *
    FROM users
`;
```

### Summary com `*`

```rsts
const user: UserSummary = sql`
    SELECT *
    FROM users
`;
```

### JOIN com campos únicos

```rsts
const result: UserPost = sql`
    SELECT *
    FROM users u
    JOIN posts p ON p.user_id = u.id
`;
```

### JOIN com alias

```rsts
const result: UserPost = sql`
    SELECT
        u.id AS userId,
        p.id AS postId,
        p.title
    FROM users u
    JOIN posts p ON p.user_id = u.id
`;
```

### Agregação

```rsts
const count: UserCount = sql`
    SELECT COUNT(*) AS total
    FROM users
`;
```

---

## Testes negativos

### Sem tipo de destino

```rsts
const user = sql`
    SELECT *
    FROM users
`;
```

### Coluna inexistente

```rsts
const user: User = sql`
    SELECT naem
    FROM users
`;
```

### Campo faltando

```rsts
const user: UserSummary = sql`
    SELECT id
    FROM users
`;
```

### JOIN ambíguo

```rsts
const result: UserPost = sql`
    SELECT *
    FROM users u
    JOIN posts p ON p.user_id = u.id
`;
```

Quando `UserPost` contém `id`.

### Parâmetro incompatível

```rsts
const id: string = "10";

const user: User = sql`
    SELECT *
    FROM users
    WHERE id = ${id}
`;
```

### Identificador dinâmico

```rsts
const table: string = "users";

const user: User = sql`
    SELECT *
    FROM ${table}
`;
```

---

## Decisões finais

- Toda query exige tipo de destino explícito.
- `SELECT *` é permitido, mas deve ser reescrito para as colunas da interface.
- Interface completa retorna todos os campos da interface.
- Interface parcial retorna apenas os campos da interface.
- O banco não deve receber `SELECT *` quando o compilador conseguir reescrever.
- Em JOIN, o compilador pode reescrever `*` apenas quando cada propriedade da interface tem origem única.
- Ambiguidade deve gerar erro.
- Colunas computadas precisam de alias.
- Parâmetros interpolados viram prepared statements.
- Identificadores dinâmicos são proibidos por padrão.
- O objeto final deve conter somente os campos da interface de destino.
- O recurso deve integrar com LSP, linter, CI, schema introspection e documentação.
