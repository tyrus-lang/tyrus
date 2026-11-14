---
title: ErrorBoundary
description: Capture errores de runtime en subárboles de componentes y muestre UI de fallback en tyrus:web.
---

# ErrorBoundary

`<ErrorBoundary>` captura excepciones en tiempo de ejecución y errores no controlados ocurridos durante el renderizado de componentes secundarios o en efectos reactivos, mostrando una interfaz de respaldo amigable en lugar de detener toda la aplicación.

<SignatureBlock label="Firma">&lt;ErrorBoundary fallback={fallbackNode | ((err: WebError, reset: () =&gt; void) =&gt; VNode)}&gt;{children}&lt;/ErrorBoundary&gt;</SignatureBlock>

## Uso

Pase un elemento JSX o una función que recibe el error y una devolución de llamada de reinicio a la propiedad `fallback`:

```tyrus
import { ErrorBoundary, WebError, VNode } from "tyrus:web";

export const SafeSection = (): VNode => {
    return (
        <ErrorBoundary
            fallback={(err: WebError, reset: () => void): VNode => (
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

Cuando se produce una excepción:
1. El ErrorBoundary intercepta el fallo y lo aísla del resto de la página.
2. La vista de `fallback` se renderiza en lugar del subárbol afectado.
3. Invocar la función `reset` borra el estado de error y realiza un nuevo intento de renderizado de los componentes secundarios.

## Referencia de Interfaz

Consulte [`ErrorBoundaryProps`](./types.md#errorboundaryprops) para obtener los detalles completos de la interfaz.
