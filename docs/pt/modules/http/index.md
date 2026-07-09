---
title: rsts:http
description: APIs HTTP nativas para services rsts e projetos API gerados.
---

# rsts:http

`rsts:http` é a superfície HTTP nativa para servidor e rotas. Ele foi pensado para projetos API gerados com `rsts new --target api` e para services explícitos que precisam de helpers tipados de request e response.

## Imports

```typescript
import { HttpStatus, serve } from "rsts:http";
```

## Status codes

Prefira membros de `HttpStatus` em vez de códigos numéricos crus. A regra de lint `http-no-raw-status-code` avisa quando uma resposta usa um inteiro diretamente.

```typescript
import { HttpStatus } from "rsts:http";

export function health(reply: HttpReply): void {
    reply.status(HttpStatus.Ok).send({ ok: true });
}
```

## Replies

Controllers devem completar todo caminho de sucesso com a API oficial de reply.

```typescript
export function createUserController(reply: HttpReply): void {
    reply.status(HttpStatus.Created).send({ id: 1 });
}
```

`controller-must-send-response` valida isso em tempo de lint para projetos com target API.

## Camadas de API

Projetos API gerados seguem camadas route, controller, service e repository. Arquivos de route declaram roteamento HTTP, controllers traduzem fronteiras HTTP, services contêm comportamento de negócio e repositories concentram acesso direto ao banco.

```typescript
// routes/users.rsts
router.post("/users", createUserController);

// controllers/users.rsts
export function createUserController(reply: HttpReply): void {
    reply.status(HttpStatus.Created).send({ ok: true });
}
```

As regras de lint de API mantêm as camadas separadas: controllers não devem acessar o banco diretamente, services não devem depender de `HttpReply` e repositories não devem lançar erros da camada HTTP.

## Erros

Falhas de runtime e validação devem passar por helpers de runtime e escrever diagnósticos em stderr. Corpos normais de resposta continuam fazendo parte da resposta HTTP, não do stdout do terminal.
