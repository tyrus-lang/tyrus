---
title: createRouter
description: Crie um router HTTP por tyrus:http.
---

# createRouter

`createRouter` cria um router HTTP nativo. Rotas são declaradas com um objeto de rota: `response` mapeia cada status code para a interface que descreve seu payload, e `handler` recebe `(request, reply)`. Todo status que um handler envia precisa estar declarado em `response`, então `reply.status(...).send(...)` é validado contra o schema.

<SignatureBlock>createRouter(): HttpRouter</SignatureBlock>



<!-- @include: ../../../.fragments/modules/http/create-router/createrouter.md -->
## Padrões de rota

O router suporta métodos HTTP padrão e parâmetros de path:

<!-- @include: ../../../.fragments/modules/http/create-router/route-patterns.md -->

## Tratamento de erros

Use construtores `HttpError` para retornar respostas de erro tipadas:

<!-- @include: ../../../.fragments/modules/http/create-router/error-handling.md -->
