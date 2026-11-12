---
title: Tipos de tyrus:web
description: Tipos y representaciones de error exportados por tyrus:web.
---

# Tipos de tyrus:web

::: tip Los tipos deben importarse por nombre
Como en todos los módulos nativos de Tyrus, las interfaces exportadas por `tyrus:web` deben importarse explícitamente por nombre al usarse en anotaciones de tipo.
:::

## VNode

`VNode` representa un elemento virtual del DOM, fragmento o valor de retorno de componente. Consulta la documentación dedicada de [`VNode`](./vnode.md) para conocer detalles sobre su ciclo de vida e integración con plantillas.

## WebError

`WebError` representa un error de runtime ocurrido durante el montaje en el DOM, despacho de signals o ejecución de la aplicación web.

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `code` | `string` | Identificador estable del error (como `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Explicación descriptiva y legible del error. |

<!-- @include: ../../../.fragments/modules/web/types/error.md -->
