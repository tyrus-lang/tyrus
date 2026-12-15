---
title: Route
description: Declare patrones de ruta URL y componentes de vista asociados.
---

# Route

`<Route>` declara un patrón de ruta URL y asocia una función componente o elemento de virtual DOM para renderizar cuando la ubicación del navegador coincide con dicho patrón.

<SignatureBlock label="Firma">Route(props: RouteProps)</SignatureBlock>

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
    const id: string = params?.get("id") ?? "unknown";
    return (
        <div>
            <h1>User Profile #{id}</h1>
        </div>
    );
};
```

### Ruta Comodín de Respaldo

Utilice `*` para capturar cualquier ruta que no haya coincidido con un patrón anterior, típicamente usado para páginas de error 404:

```tyrus
<Route path="*" component={NotFoundPage} />
```

## Chunks por Ruta

Las compilaciones web emiten cada módulo importado que exporta un componente usado por una ruta como un chunk JavaScript separado. El componente de la ruta y su hoja de estilos con ámbito correspondiente se cargan en la primera renderización; la vista inicial muestra un estado de carga y un fallo de descarga muestra un botón para reintentar. Los módulos compartidos y el runtime reactivo permanecen en `app.js`, y los chunks de ruta importan sus símbolos compartidos desde ese archivo de entrada. Los archivos generados se escriben en `target/web/chunks/` y `dist/chunks/`; `module-graph.json` enumera cada chunk y hoja de estilos. Los nombres de los chunks incluyen una huella del contenido, por lo que los cambios en el código o los estilos de la ruta generan URL nuevas.

Esta división es automática para referencias `component={...}` en rutas que apuntan a exports de módulos Tyrus importados. Los componentes inline, `element={...}` e imports que no sean de rutas permanecen en el bundle inicial.

Usa `<Link to="/reports" prefetch={true}>Reports</Link>` o la misma propiedad en `<NavLink>` para iniciar la carga del chunk de ruta correspondiente al pasar el puntero o al recibir foco del teclado. La precarga es opcional; sin la propiedad, el código de la ruta se descarga cuando se renderiza. La precarga y la navegación simultáneas comparten la misma carga en curso.

```tyrus
import { Link } from "tyrus:web";

export const ReportsLink = () => <Link to="/reports" prefetch={true}>Reports</Link>;
```

## Verificación de Integración en el Navegador

Después de compilar la aplicación de ejemplo en `../tyrus-web`, ejecuta `npm run web:browser:test` en el repositorio Tyrus. La verificación requiere Google Chrome o Chromium (define `CHROME_BIN` si el ejecutable no está en el `PATH`) y valida actualizaciones del DOM dirigidas por signals, el descarte y el montaje nuevo del owner de ruta, el aislamiento de los chunks iniciales, la reutilización de la precarga, los fallos recuperables de descarga y los reintentos, además de la ventana separada del inspector de desarrollo. Cuando el bundle incluye instrumentación de desarrollo, también verifica que los source maps relacionen el bundle principal y un chunk de ruta con archivos Tyrus.
