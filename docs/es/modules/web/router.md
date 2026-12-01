---
title: Router y Routes
description: Contenedor declarativo de enrutamiento para aplicaciones de página única (SPA).
---

# Router y Routes

`Router` y `Routes` forman la base para el enrutamiento de aplicaciones de página única (Single Page Application - SPA) en `tyrus:web`.

<SignatureBlock label="Firma">Router(props: { base?: string }, ...children: VNode[])
Routes(props: any, ...children: VNode[])</SignatureBlock>

## Visión General

- `<Router>` configura los escuchadores de historial del navegador (`popstate` y `hashchange`). Admite la navegación estándar por historial de HTML5 (`pushState`) y el enrutamiento basado en hash (`#/ruta`) para previsualizaciones de archivos locales. Define la propiedad opcional `base` cuando la aplicación se publica bajo un prefijo de URL; las declaraciones de rutas y los destinos de `Link` siguen siendo relativos a la raíz de la aplicación.
- `<Routes>` inspecciona la señal reactiva de la ruta activa y renderiza el [`<Route>`](./route.md) correspondiente. Al descartar el subárbol propietario del router, se eliminan los listeners `popstate` y `hashchange` cuando desaparece el último router activo.

## Uso

```tyrus
import { Router, Routes, Route } from "tyrus:web";
import { Header } from "./components/Header";
import { HomePage } from "./pages/HomePage";
import { AboutPage } from "./pages/AboutPage";
import { NotFoundPage } from "./pages/NotFoundPage";

export const App = () => {
    return (
        <Router>
            <div class="layout">
                <Header />
                <main class="main-content">
                    <Routes>
                        <Route path="/" component={HomePage} />
                        <Route path="/about" component={AboutPage} />
                        <Route path="*" component={NotFoundPage} />
                    </Routes>
                </main>
            </div>
        </Router>
    );
};
```

La coincidencia usa la ruta normalizada: se reducen las barras repetidas y finales, mientras que las cadenas de consulta y los fragmentos siguen disponibles mediante `location()`, pero no afectan a la coincidencia. Los segmentos dinámicos se descodifican por porcentaje; un escape malformado se trata como una ruta sin coincidencia, por lo que una ruta wildcard puede mostrar la página de no encontrado sin lanzar un error. Un wildcard terminal (`*`) coincide con cero o más segmentos y expone el resto descodificado en `params["*"]`. `navigate` crea entradas en el historial del navegador, y volver/avanzar actualiza la ruta activa mientras conserva las cadenas de consulta y los fragmentos para `location()`. Al cambiar de ruta, se descarta el owner del componente anterior antes de renderizar el siguiente. Los elementos de diseño persistentes situados fuera de `<Routes>` (como `<Header>` o una barra lateral) permanecen montados y conservan su estado interno durante las transiciones de página.

## Rutas Anidadas

Anida elementos `<Route>` para componer diseños en varios niveles. Cada diseño padre renderiza `<Outlet />` en el lugar donde debe aparecer su hijo activo. La ruta coincidente más profunda se renderiza dentro del outlet de cada ancestro, y cada componente de ruta recibe los parámetros combinados capturados por la cadena coincidente.

```tyrus
import { Outlet, Route, Routes } from "tyrus:web";
import { ProjectPage } from "./pages/ProjectPage";
import { TaskPage } from "./pages/TaskPage";

const OrganizationLayout = () => <section><Outlet /></section>;
const ProjectLayout = () => <article><Outlet /></article>;

export const OrganizationRoutes = () => (
    <Routes>
        <Route path="/orgs/:orgId" component={OrganizationLayout}>
            <Route path="projects/:projectId" component={ProjectLayout}>
                <Route path="tasks/:taskId" component={TaskPage} />
            </Route>
        </Route>
    </Routes>
);
```

Las rutas anidadas son relativas a la ruta padre; las rutas que comienzan con `/` siguen siendo absolutas. Un padre sin un hijo coincidente todavía puede coincidir con su propia ruta exacta. Cuando cambia la cadena activa, se descartan los owners de componentes de la cadena anterior y se crean owners para la nueva. `renderToString` serializa los outlets anidados como HTML estático y no los hidrata en el navegador.
