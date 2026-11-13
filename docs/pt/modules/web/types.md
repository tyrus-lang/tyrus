---
title: Tipos de tyrus:web
description: Tipos e representações de erro exportados por tyrus:web.
---

# Tipos de tyrus:web

::: tip Tipos devem ser importados por nome
Como em todos os módulos nativos do Tyrus, interfaces exportadas por `tyrus:web` devem ser importadas explicitamente por nome ao serem referenciadas em anotações de tipo.
:::

## VNode

`VNode` representa um elemento, fragmento ou retorno de componente de virtual DOM. Consulte a documentação dedicada de [`VNode`](./vnode.md) para detalhes sobre seu ciclo de vida.

## RouteProps

Propriedades passadas para [`Route`](./route.md) e recebidas pelos componentes de página:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `path` | `string` | O padrão de URL a ser correspondido. |
| `component` | `unknown?` | Função componente opcional a ser renderizada. |
| `element` | `unknown?` | Elemento JSX opcional a ser renderizado. |
| `params` | `unknown?` | Parâmetros dinâmicos extraídos da URL. |

## LinkProps

Propriedades aceitas por [`Link`](./link.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `to` | `string` | Caminho de destino da rota. |
| `class` | `string?` | Nome opcional de classe CSS. |

## NavLinkProps

Propriedades aceitas por [`NavLink`](./link.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `to` | `string` | Caminho de destino da rota. |
| `class` | `string?` | Nome de classe CSS base. |
| `activeClass` | `string?` | Classe CSS aplicada quando ativo (padrão: `"active"`). |

## WebError

`WebError` representa um erro em tempo de execução ocorrido durante montagem no DOM, despacho de sinais ou execução da aplicação web.

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `code` | `string` | Identificador estável do erro (ex: `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Descrição legível da falha. |
