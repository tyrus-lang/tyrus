---
title: Renderizado en el Servidor
description: Renderiza árboles de componentes del virtual DOM a cadenas HTML estáticas con renderToString en tyrus:web.
---

# Renderizado en el Servidor (SSR)

`renderToString` transforma árboles del virtual DOM, componentes reactivos y controles de flujo en cadenas HTML estáticas. Es ideal para generación en servidor, pre-renderizado, optimización en motores de búsqueda (SEO) o pruebas en entornos headless.

<SignatureBlock label="Firma">renderToString(vnode: VNode) -&gt; string</SignatureBlock>

## Uso

Pasa cualquier VNode o árbol de componentes directamente a `renderToString`:

```tyrus
import { renderToString, VNode } from "tyrus:web";

interface HeaderProps {
    title: string;
}

export const PageHeader = (props: HeaderProps): VNode => {
    return (
        <header class="app-header">
            <h1>{props.title}</h1>
            <p>Static server-rendered layout</p>
        </header>
    );
};

export const generateHtml = (): string => {
    return renderToString(<PageHeader title="Welcome to Tyrus" />);
};
```

## Características

1. **Formato de Etiquetas y Elementos Void**: genera correctamente etiquetas de autocierre para elementos void (`<input>`, `<img>`, `<hr>`) y etiquetas de cierre para contenedores.
2. **Escape de Atributos y Textos**: previene inyecciones escapando valores dinámicos de atributos y texto.
3. **Evaluación de Control de Flujo**: resuelve componentes `<Show>`, `<For>`, `<Switch>`, `<Match>`, `<ErrorBoundary>` y `<Suspense>` a sus salidas renderizadas inmediatas.
4. **Cero Dependencia del Navegador**: se ejecuta en entornos de servidor headless, tuberías de CLI y navegadores.

## Referencia de la API

| Función | Firma | Descripción |
|---------|-------|-------------|
| `renderToString` | `(vnode: VNode) => string` | Serializa un árbol de componentes del virtual DOM a una cadena HTML. |
