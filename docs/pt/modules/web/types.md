---
title: Tipos de tyrus:web
description: Tipos e representações de erro exportados por tyrus:web.
---

# Tipos de tyrus:web

::: tip Tipos precisam ser importados por nome
Como em todos os módulos nativos do Tyrus, interfaces exportadas por `tyrus:web` devem ser importadas explicitamente por nome ao serem utilizadas em anotações de tipo.
:::

## VNode

`VNode` representa um elemento virtual do DOM, fragmento ou valor de retorno de componente. Consulte a documentação dedicada do [`VNode`](./vnode.md) para detalhes sobre seu ciclo de vida e integração com templates.

## WebError

`WebError` representa um erro de runtime ocorrido durante a montagem no DOM, disparo de signals ou execução da aplicação web.

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `code` | `string` | Identificador estável de erro (como `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Explicação descritiva legível do erro. |

<!-- @include: ../../../.fragments/modules/web/types/error.md -->
