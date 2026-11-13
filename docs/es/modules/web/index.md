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

Tyrus integra la sintaxis HTML y JSX directamente en el compilador. Los componentes de función que devuelven elementos JSX o HTML tienen su tipo de retorno inferido automáticamente como [`VNode`](./vnode.md). No es necesario importar `VNode` ni declarar la anotación `: VNode` en la firma de los componentes:

- **Inferencia Automática de Tipo**: el compilador infiere `VNode` para cualquier función que devuelva elementos JSX o fragmentos, manteniendo las firmas de los componentes limpias e idiomáticas.
- **Etiquetas**: Nombres en minúsculas (`<div>`, `<main>`, `<button>`) crean elementos HTML estándar. Nombres en PascalCase (`<Counter />`, `<App />`) invocan funciones de componentes.
- **Atributos**: Literales de texto (`class="card"`) y expresiones dinámicas (`id={props.id}`) vinculan atributos y manejadores de eventos.
- **Fragmentos**: `<>...</>` agrupa elementos hermanos sin añadir un elemento DOM adicional de envoltura.
- **Interpolación**: `{expr}` inserta valores de forma segura con escape automático de texto.

## Scoped CSS Co-located

Tyrus Web aplica ámbito automático a las hojas de estilo de los componentes sin necesidad de configuración:

- **Convención de Archivos Hermanos**: ubicar un archivo `.css` junto a un componente `.tyr` con el mismo nombre (por ejemplo, `src/components/Header.css` junto a `src/components/Header.tyr`) los vincula automáticamente.
- **Cero Imports**: no es necesario escribir `@import` en `style.css` ni importar manualmente el `.css` dentro del `.tyr`.
- **Prevención de Colisiones**: el compilador añade el atributo `data-tyr="<Componente>"` en los elementos HTML nativos y transforma los selectores (por ejemplo, `.nav-item` se convierte en `[data-tyr="Header"] .nav-item, [data-tyr="Header"].nav-item`), asegurando que las reglas no interfieran entre componentes.
- **Salida Compilada**: durante `tyrus build`, los estilos de los componentes se compilan en `target/web/app.css` y se inyectan dinámicamente en el `<head>` del documento.

## Props Reactivas y Atributos Dinámicos

- **Props como Getters Reactivos**: al pasar expresiones dinámicas o signals a componentes hijos (`<Header currentRoute={route} />`), el compilador las emite como getters reactivos (`get currentRoute() { return route(); }`).
- **Vinculaciones Granulares en el DOM**: las expresiones dinámicas en atributos nativos (como `class={props.currentRoute === "signal" ? "active" : ""}`) se envuelven en accesores reactivos, permitiendo actualizaciones puntuales sin volver a renderizar todo el árbol.

## Tipos

| Tipo | Descripción |
|------|-------------|
| [`VNode`](./vnode.md) | Nodo opaco del Virtual DOM generado por elementos JSX y helpers web. |
| [`WebError`](./types.md#weberror) | Error estructurado devuelto o lanzado en operaciones del runtime web. |

## Ejemplo

<!-- @include: ../../../.fragments/modules/web/index/example.md -->
