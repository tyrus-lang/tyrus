---
title: Route
description: Declare patrones de ruta URL y componentes de vista asociados.
---

# Route

`<Route>` declara un patrón de ruta URL y asocia una función componente o elemento de virtual DOM para renderizar cuando la ubicación del navegador coincide con dicho patrón.

<SignatureBlock label="Firma">Route(props: RouteProps): VNode</SignatureBlock>

`<Route>` está diseñado para colocarse directamente como hijo de [`<Routes>`](./router.md).

## RouteProps

| Propiedad | Tipo | Descripción |
|-----------|------|-------------|
| `path` | `string` | El patrón de URL a coincidir (ej: `"/"`, `"/users"`, `"/users/:id"` o `"*"`). |
| `component` | `unknown?` | Función componente a instanciar cuando la ruta esté activa. |
| `element` | `unknown?` | Función componente o elemento JSX a renderizar cuando esté activa. |

## Patrones de Ruta

### Coincidencia Exacta

```tyrus
<Route path="/" component={HomePage} />
<Route path="/dashboard" component={DashboardPage} />
```

### Parámetros Dinámicos

Utilice dos puntos (`:nombreParam`) para capturar segmentos dinámicos de la URL:

```tyrus
<Route path="/users/:id" component={UserProfilePage} />
```

Dentro de `UserProfilePage`, acceda al parámetro capturado a través de [`params()`](./router-primitives.md) o mediante la propiedad `params` de `RouteProps`:

```tyrus
import { RouteProps } from "tyrus:web";

export const UserProfilePage = ({ params }: RouteProps) => {
    return (
        <div>
            <h1>User Profile #{params.id}</h1>
        </div>
    );
};
```

### Ruta Comodín de Respaldo

Utilice `*` para capturar cualquier ruta que no haya coincidido con un patrón anterior, típicamente usado para páginas de error 404:

```tyrus
<Route path="*" component={NotFoundPage} />
```
