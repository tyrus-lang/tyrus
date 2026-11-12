---
title: tyrus:web
description: Primitivas reactivas para aplicaciones web frontend y montaje en el DOM.
---

# tyrus:web

`tyrus:web` proporciona las primitivas esenciales para construir aplicaciones web reactivas en Tyrus. Incluye reactividad granular mediante signals, plantillas de Virtual DOM con sintaxis nativa JSX/HTML y montaje en el DOM del navegador.

Al compilar con el objetivo web (`"target": "web"` en `tyrus.json`), el compilador transforma elementos JSX y HTML directamente en estructuras livianas de [`VNode`](./vnode.md).

## Imports

<SignatureBlock label="Imports">import { VNode, WebError, computed, effect, mount, rawHtml, signal } from "tyrus:web";</SignatureBlock>

## Funciones

| Elemento | Firma | Propósito |
|----------|-------|-----------|
| `mount` | `(selector: string, root: VNode) => void` | Monta un árbol de componentes en el elemento del DOM que coincide con el selector. |
| `signal` | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Crea un estado reactivo granular con getter y setter. |
| `computed` | `<T>(fn: () => T) => Signal<T>` | Crea un valor reactivo derivado que se actualiza automáticamente cuando cambian sus dependencias. |
| `effect` | `(fn: () => void) => void` | Ejecuta una función con efectos secundarios que rastrea signals y se vuelve a ejecutar cuando cambian. |
| `rawHtml` | `(html: string) => VNode` | Produce un VNode a partir de HTML sin procesar y sin escape automático. |

## Virtual DOM y Plantillas

Tyrus integra la sintaxis HTML y JSX directamente en el compilador. Los componentes de función devuelven [`VNode`](./vnode.md), que representa un elemento, texto o fragmento en el Virtual DOM:

- **Etiquetas**: Nombres en minúsculas (`<div>`, `<main>`, `<button>`) crean elementos HTML estándar. Nombres en PascalCase (`<Counter />`, `<App />`) invocan funciones de componentes.
- **Atributos**: Literales de texto (`class="card"`) y expresiones dinámicas (`id={props.id}`) vinculan atributos y manejadores de eventos.
- **Fragmentos**: `<>...</>` agrupa elementos hermanos sin añadir un elemento DOM adicional de envoltura.
- **Interpolación**: `{expr}` inserta valores de forma segura con escape automático de texto.

## Tipos

| Tipo | Descripción |
|------|-------------|
| [`VNode`](./vnode.md) | Nodo opaco del Virtual DOM generado por elementos JSX y helpers web. |
| [`WebError`](./types.md#weberror) | Error estructurado devuelto o lanzado en operaciones del runtime web. |

## Ejemplo

<!-- @include: ../../../.fragments/modules/web/index/example.md -->
