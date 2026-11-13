---
title: navigate
description: Dispara transiciones de ruta de SPA programáticamente mediante código.
---

# navigate

`navigate` actualiza la ubicación del navegador y conmuta las rutas del cliente mediante código.

<SignatureBlock label="Firma">navigate(to: string): void</SignatureBlock>

A diferencia de los enlaces declarativos, `navigate` se invoca de manera imperativa desde controladores de eventos, funciones asíncronas o envíos de formularios.

## Uso

```tyrus
import { navigate } from "tyrus:web";

export const LoginForm = () => {
    const handleLogin = () => {
        // Perform authentication...
        navigate("/dashboard");
    };

    return (
        <form onSubmit={handleLogin}>
            <button type="submit">Sign In</button>
        </form>
    );
};
```

`navigate` añade la nueva ruta al historial del navegador, emite una actualización en la señal interna del enrutador y hace que `<Routes>` actualice las vistas sin recargar la página.
