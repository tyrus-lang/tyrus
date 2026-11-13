---
title: tyrus:web
description: Primitivas reactivas para aplicaciones web frontend y montaje en el DOM.
---

# tyrus:web

`tyrus:web` proporciona las primitivas esenciales para construir aplicaciones web reactivas en Tyrus. Incluye reactividad granular mediante signals, plantillas de Virtual DOM con sintaxis nativa JSX/HTML y montaje en el DOM del navegador.

Al compilar con el objetivo web (`"target": "web"` en `tyrus.json`), el compilador transforma elementos JSX y HTML directamente en estructuras livianas de [`VNode`](./vnode.md).

## Imports

<SignatureBlock label="Imports">import { Link, NavLink, Outlet, Route, Router, Routes, VNode, WebError, computed, effect, loadWasm, mount, navigate, rawHtml, signal, useLocation, useParams } from "tyrus:web";</SignatureBlock>

## Funciones y Componentes

| Elemento | Firma | Propósito |
|----------|-------|-----------|
| `mount` | `(selector: string, root: VNode) => void` | Monta un árbol de componentes en el elemento del DOM que coincide con el selector. |
| `signal` | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Crea un estado reactivo granular con getter y setter. |
| `computed` | `<T>(fn: () => T) => Signal<T>` | Crea un valor reactivo derivado que se actualiza automáticamente cuando cambian sus dependencias. |
| `effect` | `(fn: () => void) => void` | Ejecuta una función con efectos secundarios que rastrea signals y se vuelve a ejecutar cuando cambian. |
| `rawHtml` | `(html: string) => VNode` | Produce un VNode a partir de HTML sin procesar y sin escape automático. |
| `Router` | `(props: any, ...children: VNode[]) => VNode` | Contenedor principal del enrutador que escucha eventos de navegación del navegador. |
| `Routes` | `(props: any, ...children: VNode[]) => VNode` | Selector reactivo de rutas que actualiza quirúrgicamente las vistas activas. |
| `Route` | `(props: RouteProps) => VNode` | Declara un patrón de ruta URL y su componente asociado. |
| `Link` | `(props: LinkProps, ...children: VNode[]) => VNode` | Renderiza un enlace `<a>` con navegación SPA sin recargar la página. |
| `NavLink` | `(props: NavLinkProps, ...children: VNode[]) => VNode` | Enlace reactivo que aplica automáticamente la clase `active` cuando coincide con la URL. |
| `Outlet` | `() => VNode` | Marcador de posición para renderizar contenido de rutas hijas en diseños persistentes. |
| `navigate` | `(to: string) => void` | Dispara navegación programática en el cliente. |
| `useParams` | `() => any` | Retorna un signal reactivo con los parámetros extraídos de la ruta (como `:id`). |
| `useLocation` | `() => any` | Retorna signals reactivos para pathname, search query y hash. |
| `loadWasm` | `<T = any>(url: string) => Promise<T>` | Carga e instancia módulos WebAssembly retornando exportaciones limpias y tipadas. |

## Virtual DOM y Plantillas

Tyrus integra la sintaxis HTML y JSX directamente en el compilador. Los componentes de función que devuelven elementos JSX o HTML tienen su tipo de retorno inferido automáticamente como [`VNode`](./vnode.md). No es necesario importar `VNode` ni declarar la anotación `: VNode` en la firma de los componentes:

- **Inferencia Automática de Tipo**: el compilador infiere `VNode` para cualquier función que devuelva elementos JSX o fragmentos, manteniendo las firmas de los componentes limpias e idiomáticas.
- **Etiquetas**: Nombres en minúsculas (`<div>`, `<main>`, `<button>`) crean elementos HTML estándar. Nombres en PascalCase (`<Counter />`, `<App />`) invocan funciones de componentes.
- **Atributos**: Literales de texto (`class="card"`) y expresiones dinámicas (`id={props.id}`) vinculan atributos y manejadores de eventos.
- **Fragmentos**: `<>...</>` agrupa elementos hermanos sin añadir un elemento DOM adicional de envoltura.
- **Interpolación**: `{expr}` inserta valores de forma segura con escape automático de texto.

## Scoped CSS Co-located

Tyrus Web aplica ámbito automático a las hojas de estilo de los componentes sin necesidad de configuración:

- **Convención de Archivos Hermanos**: ubicar un archivo `.css` junto a un componente `.tyr` con el mismo nombre (por ejemplo, `src/components/Header.css` junto a `src/components/Header.tyr`) los vincula automáticamente.
- **Cero Imports**: no es necesario escribir `@import` en `style.css` ni importar manualmente el `.css` dentro del `.tyr`.
- **Prevención de Colisiones**: el compilador añade el atributo `data-tyr="<Componente>"` en los elementos HTML nativos y transforma los selectores (por ejemplo, `.nav-item` se convierte en `[data-tyr="Header"] .nav-item, [data-tyr="Header"].nav-item`), asegurando que las reglas no interfieran entre componentes.
- **Salida Compilada**: durante `tyrus build`, los estilos de los componentes se compilan en `target/web/app.css` y se inyectan dinámicamente en el `<head>` del documento.

## Props Reactivas y Atributos Dinámicos

- **Props como Getters Reactivos**: al pasar expresiones dinámicas o signals a componentes hijos (`<Header currentRoute={route} />`), el compilador las emite como getters reactivos (`get currentRoute() { return route(); }`).
- **Vinculaciones Granulares en el DOM**: las expresiones dinámicas en atributos nativos (como `class={props.currentRoute === "signal" ? "active" : ""}`) se envuelven en accesores reactivos, permitiendo actualizaciones puntuales sin volver a renderizar todo el árbol.

## Router SPA Declarativo

`tyrus:web` incluye un enrutador del lado del cliente basado en signals inspirado en arquitecturas reactivas modernas:

- **Enrutamiento Basado en Signals**: el estado del enrutador se gestiona mediante un signal reactivo `currentPath`. Componentes de diseño persistente como `<Header>` no se vuelven a montar durante las transiciones de página; solo el contenido activo se actualiza quirúrgicamente.
- **`<Router>` y `<Routes>`**: envuelve tu árbol en `<Router>` y declara las ramas dentro de `<Routes>`.
- **`<Route path="..." component={...} />`**: asigna rutas exactas (`/signal`), comodines (`*`) o rutas parametrizadas (`/user/:id`).
- **`<NavLink to="...">` frente a `<Link to="...">`**: `<Link>` intercepta clics para navegación SPA sin recargar la página. `<NavLink>` además escucha el signal de ruta y activa automáticamente la clase CSS `active`.
- **`navigate(path)` y `useParams()`**: utilidades para navegación imperativa y lectura tipada de parámetros de ruta.

## Módulos WebAssembly (`src/wasm/`)

Tyrus automatiza el desarrollo con WebAssembly en proyectos web:

- **Detección Automática de Directorio**: cualquier archivo `.tyr` dentro de `src/wasm/` (como `src/wasm/math.tyr`) es detectado automáticamente por `tyrus build`.
- **Separación Limpia de Salida**: binarios nativos `.wasm` se compilan directamente en `public/wasm/<modulo>.wasm`, manteniendo `src/wasm/` con código fuente puro.
- **Compilación Nativa a WASM**: compila el código fuente usando el backend LLVM nativo de WebAssembly de Tyrus directamente a binarios `.wasm`, sin scripts manuales ni dependencias externas.
- **Helper `loadWasm(url)`**: función de runtime integrada que realiza la descarga, instanciación, manejo de panic y expone las funciones exportadas limpias y tipadas. Acepta el nombre simple del módulo (`loadWasm("math")`) o una ruta explícita (`loadWasm("./public/wasm/math.wasm")`).

## Distribución para Producción (`dist/`)

Ejecutar `tyrus build` genera una carpeta de distribución autocontenida en `dist/`:

- **HTML Limpio**: `dist/index.html` referencia paquetes relativos limpios (`./app.css` y `./app.js`) sin ninguna mención a carpetas internas de `target/`.
- **CSS Consolidado**: unifica hojas de estilo globales (`style.css`) y estilos de componentes (`[data-tyr="..."]`) en `dist/app.css`.
- **Archivos Estáticos Estructurados**: copia íntegramente la carpeta `public/` en `dist/public/`, manteniendo los activos organizados (`dist/public/wasm/<modulo>.wasm`, `dist/public/favicon.png`, `dist/public/tyrus-logo.png`) sin contaminar la raíz de `dist/`.

## Tipos

| Tipo | Descripción |
|------|-------------|
| [`VNode`](./vnode.md) | Nodo opaco del Virtual DOM generado por elementos JSX y helpers web. |
| [`WebError`](./types.md#weberror) | Error estructurado devuelto o lanzado en operaciones del runtime web. |
| `RouteProps` | Propiedades de declaración de ruta: `{ path: string, component?: unknown }`. |
| `LinkProps` | Propiedades de enlaces de cliente: `{ to: string, class?: string }`. |
| `NavLinkProps` | Propiedades de enlaces reactivos: `{ to: string, class?: string, activeClass?: string }`. |

## Ejemplo

<!-- @include: ../../../.fragments/modules/web/index/example.md -->
