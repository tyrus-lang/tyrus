---
title: Serialización de HTML Estático
description: Serializa un árbol virtual DOM de tyrus:web a una cadena HTML estática con renderToString.
---

# Serialización de HTML Estático

`renderToString` serializa sincrónicamente un árbol virtual DOM en una cadena HTML. Es útil para snapshots, pruebas headless y generación de fragmentos estáticos cuando quien llama ya controla la respuesta del documento contenedor. No es un sistema de renderizado en servidor ni de hidratación: no se integra con `tyrus:http`, no espera recursos, no emite marcadores de hidratación ni asocia comportamiento a nodos DOM existentes.

<SignatureBlock label="Firma">renderToString(vnode: VNode) -&gt; string</SignatureBlock>

## Uso

Pasa cualquier VNode o árbol de componentes directamente a `renderToString`:

```tyrus
import { renderToString } from "tyrus:web";

interface HeaderProps {
    title: string;
}

export const PageHeader = (props: HeaderProps) => {
    return (
        <header class="app-header">
            <h1>{props.title}</h1>
            <p>Static HTML fragment</p>
        </header>
    );
};

export const generateHtml = (): string => {
    return renderToString(<PageHeader title="Welcome to Tyrus" />);
};
```

## Comportamiento y límites

1. **Formato de Etiquetas y Elementos Void**: genera correctamente etiquetas de autocierre para elementos void (`<input>`, `<img>`, `<hr>`) y etiquetas de cierre para contenedores.
2. **Escape de Atributos y Textos**: previene inyecciones escapando valores dinámicos de atributos y texto.
3. **Evaluación Síncrona del Control de Flujo**: evalúa `<Show>`, `<For>`, `<Switch>`, `<Match>` y `<ErrorBoundary>` con sus valores actuales. `<Suspense>` serializa sus hijos inmediatamente y no espera recursos pendientes.
4. **Sin Dependencia del Navegador para Serializar**: el serializador no requiere DOM, pero el ciclo de vida del navegador y la hidratación quedan fuera de esta API.

## Referencia de la API

| Función | Firma | Descripción |
|---------|-------|-------------|
| `renderToString` | `(vnode: VNode) => string` | Serializa sincrónicamente un árbol de componentes del virtual DOM a una cadena HTML, sin gestionar solicitudes del servidor ni hidratación. |
