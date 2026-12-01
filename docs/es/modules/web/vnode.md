---
title: VNode
description: Estructura de nodos del Virtual DOM y renderizado de componentes en tyrus:web.
---

# VNode

`VNode` (Virtual DOM Node) representa un elemento virtual, nodo de texto o instancia de componente en `tyrus:web`. Cada vez que escribes etiquetas JSX o HTML en código Tyrus, el compilador genera un valor `VNode`.

Los componentes de función devuelven un `VNode`, que luego se pasa a [`mount`](./index.md) para renderizarse en el DOM real del navegador.

## Estructura Interna

`VNode` es intencionalmente un tipo opaco para el código de la aplicación. Construyes árboles de `VNode` utilizando la sintaxis estándar JSX/HTML o helpers como `unsafeRawHtml`, y los entregas a `mount`.

Internamente, el runtime y el compilador representan un `VNode` con la siguiente estructura:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `tag` | `string` | Nombre de la etiqueta HTML (como `"div"`, `"button"`, `"main"`), o un identificador especial para texto y fragmentos. |
| `children` | `VNode[]?` | Lista opcional de nodos hijos anidados. |

Al ser opaco, el código de la aplicación no lee ni modifica estos campos directamente. Esto permite que el reconciliador del runtime y el compilador optimicen la comparación del Virtual DOM, la actualización de atributos y las suscripciones de signals sin exponer detalles internos de implementación.

## Creación de VNodes

### Elementos JSX y Componentes

Cada elemento JSX genera un `VNode`. Dado que el compilador infiere `VNode` automáticamente para funciones que devuelven elementos JSX o fragmentos, importar `VNode` o anotar `: VNode` explícitamente es opcional:

```tyrus
export const Card = () => {
    return (
        <article class="card">
            <h2>Title</h2>
            <p>Card body content</p>
        </article>
    );
};
```

### Fragmentos

Para agrupar elementos hermanos sin crear una etiqueta envolvente adicional en el DOM, usa la sintaxis de fragmento `<>...</>`. Los fragmentos también producen `VNode`:

```tyrus
export const ListItems = () => {
    return (
        <>
            <li>First item</li>
            <li>Second item</li>
        </>
    );
};
```

### HTML sin Procesar

Cuando sea necesario insertar HTML sin escape en el árbol del Virtual DOM, utiliza `unsafeRawHtml`:

```tyrus
import { SafeHtml, sanitizeHtml, unsafeRawHtml } from "tyrus:web";

const safeHtml: SafeHtml = sanitizeHtml("<p>Trusted <strong>HTML</strong></p>");
const markup = unsafeRawHtml(safeHtml);
```

## Ejemplo

<!-- @include: ../../../.fragments/modules/web/vnode/example.md -->
