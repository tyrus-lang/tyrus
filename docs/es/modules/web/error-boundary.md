---
title: ErrorBoundary
description: Capture errores de runtime en subárboles de componentes y muestre UI de fallback en tyrus:web.
---

# ErrorBoundary

`<ErrorBoundary>` captura errores síncronos durante el renderizado de componentes hijos, en efectos reactivos y en controladores de eventos, además de Promises rechazadas devueltas directamente por controladores de eventos y effects y por fetchers de `resource()` creados en su subárbol hijo. Los boundaries anidados aíslan los errores de sus propios subárboles. Muestra la interfaz alternativa para estos fallos. Los errores representados por valores `Err`, incluidos los fallos de los helpers HTTP, siguen siendo datos explícitos de la aplicación y no activan el boundary.

<SignatureBlock label="Firma">&lt;ErrorBoundary fallback={fallbackNode | ((err: WebError, reset: () =&gt; void) =&gt; VNode)}&gt;{children}&lt;/ErrorBoundary&gt;</SignatureBlock>

## Uso

Pase un elemento JSX o una función que recibe el error y una devolución de llamada de reinicio a la propiedad `fallback`:

```tyrus
import { ErrorBoundary, WebError } from "tyrus:web";

const ComplexWidget = () => <section>Details</section>;

export const SafeSection = () => {
    return (
        <ErrorBoundary
            fallback={(err: WebError, reset: () => void) => (
                <div class="error-banner">
                    <p>Failed to render section: {err.message}</p>
                    <button class="btn btn-secondary" onClick={reset}>
                        Retry
                    </button>
                </div>
            )}
        >
            <ComplexWidget />
        </ErrorBoundary>
    );
};
```

## Recuperación de Errores

El boundary captura una Promise rechazada que devuelve un controlador de eventos o effect, pero no puede observar trabajo separado, como una Promise que el controlador inicia y no devuelve, una llamada posterior de temporizador o callbacks del navegador no relacionados. Maneja esos fallos explícitamente o comunícalos mediante una Promise devuelta. Cuando captura un fallo, `fallback` sustituye el subárbol hijo. Al llamar a `reset`, se borra el error y se vuelven a renderizar los hijos, recreando el subárbol con errores. Los valores `Err` no se lanzan y deben manejarse con `onfail` o `match`.

## Referencia de Interfaz

Consulte [`ErrorBoundaryProps`](./types.md#errorboundaryprops) para obtener los detalles completos de la interfaz.
