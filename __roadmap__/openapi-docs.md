# Implementação automática de OpenAPI e Swagger na rsts

## Objetivo

A linguagem rsts deve gerar automaticamente a documentação OpenAPI e a interface Swagger UI para qualquer projeto HTTP, sem que o usuário precise utilizar macros, atributos ou bibliotecas específicas.

O runtime HTTP continuará sendo implementado sobre Axum/Tokio e a geração da especificação poderá utilizar internamente uma crate como utoipa, totalmente transparente para o usuário.

---

## Princípios

- Zero configuração obrigatória.
- Nenhuma macro de OpenAPI.
- Nenhuma anotação extra nas rotas.
- Documentação sempre consistente com o código.
- Integração automática com Validator Decorations.
- Controle de acesso por Roles.

---

## Rotas

O usuário apenas define:

```rsts
router.get("/users", {
    response: User[],
    handler: getUsers,
});

router.post("/users", {
    body: CreateUserBody,
    response: User,
    handler: createUser,
});
```

A rsts gera automaticamente:

```text
/openapi.json
/docs
```

---

## Configuração dos docs

```rsts
router.docs({
    roles: [Role.Admin]
});
```

Exemplo com múltiplos papéis:

```rsts
router.docs({
    roles: [
        Role.Admin,
        Role.Manager
    ]
});
```

No futuro a estrutura pode crescer mantendo compatibilidade:

```rsts
router.docs({
    roles: [Role.Admin],
    path: "/docs",
    title: "Minha API",
    version: "1.0.0",
    description: "Documentação oficial",
    enabled: true
});
```

---

## Enum

```rsts
enum Role {
    Admin,
    Manager,
    User
}
```

Uso:

```rsts
roles: [Role.Admin, Role.Manager]
```

---

## Funcionamento

Compilador:

- lê todas as rotas;
- lê body/params/query/headers/cookies;
- lê os schemas;
- lê os Validator Decorations;
- lê o status enviado em `reply.status(...).send(...)`;
- gera OpenAPI automaticamente.

---

## Segurança

Se `roles` for informado:

- middleware é criado automaticamente;
- somente usuários autorizados acessam `/docs`.

Sem configuração:

- Debug: `/docs` habilitado.
- Release: `/docs` desabilitado por padrão (recomendação).

---

## Implementação interna

```text
rsts:http
    ↓
Adapter HTTP
    ↓
Axum
    ↓
utoipa
    ↓
Swagger UI
```

Toda essa implementação permanece interna.

---

## Roadmap

### Fase 1

- `/openapi.json`
- `/docs`
- geração automática da especificação

### Fase 2

- leitura de Validator Decorations
- exemplos automáticos

### Fase 3

- proteção por `router.docs({ roles: [...] })`

### Fase 4

- tema customizado
- título
- versão
- descrição

### Fase 5

- OAuth/JWT na Swagger UI
- botão Authorize automático

## Decisão

O usuário nunca precisa conhecer Axum, utoipa ou Swagger.
Ele apenas escreve rotas tipadas e a rsts gera toda a documentação automaticamente.

### OpenAPI e Documentação

- [ ] Mapear validators para campos nativos do OpenAPI, como `minLength` e
      `minimum`.
- [ ] Emitir extensões `x-rsts-validator` para regras customizadas, como `@cpf`.
- [ ] Documentar diferenças entre validators que viram OpenAPI nativo e
      validators que exigem extensão.
