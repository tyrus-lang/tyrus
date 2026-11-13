---
title: Router y Routes
description: Contenedor declarativo de enrutamiento para aplicaciones de página única (SPA).
---

# Router y Routes

`Router` y `Routes` forman la base para el enrutamiento de aplicaciones de página única (Single Page Application - SPA) en `tyrus:web`.

<SignatureBlock label="Firma">Router(props: any, ...children: VNode[]): VNode
Routes(props: any, ...children: VNode[]): VNode</SignatureBlock>

## Visión General

- `<Router>` configura los escuchadores de historial del navegador (`popstate` y `hashchange`). Admite la navegación estándar por historial de HTML5 (`pushState`) y el enrutamiento basado en hash (`#/ruta`) para previsualizaciones de archivos locales.
- `<Routes>` inspecciona la señal reactiva de la ruta activa y renderiza de forma quirúrgica el componente [`<Route>`](./route.md) correspondiente.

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

Los elementos de diseño persistentes situados fuera de `<Routes>` (como `<Header>` o una barra lateral) permanecen montados y conservan su estado interno durante las transiciones de página.
