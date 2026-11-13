---
title: Outlet
description: Renderiza el contenido de la ruta secundaria en diseños persistentes.
---

# Outlet

`<Outlet />` define el punto de inserción donde se renderizan las rutas secundarias dentro de un componente de diseño principal.

<SignatureBlock label="Firma">Outlet(): VNode</SignatureBlock>

Al crear diseños anidados, `<Outlet />` permite que el contenedor visual (como cabeceras o barras laterales) permanezca montado mientras las vistas secundarias cambian dinámicamente dentro del espacio reservado.

## Uso

```tyrus
import { Outlet } from "tyrus:web";
import { Sidebar } from "./Sidebar";

export const DashboardLayout = () => {
    return (
        <div class="dashboard-shell">
            <Sidebar />
            <div class="dashboard-content">
                <Outlet />
            </div>
        </div>
    );
};
```
