---
title: tyrus:web
description: Primitivas para aplicaciones web reactivas, montaje en el DOM y enrutamiento.
---

# tyrus:web

`tyrus:web` proporciona las primitivas esenciales para crear aplicaciones de página única (SPA) reactivas en Tyrus. Incluye reactividad fina basada en señales, conversión automática a Virtual DOM para plantillas nativas de JSX/HTML, CSS con ámbito por componente, un enrutador SPA declarativo e integración con WebAssembly.

## Importaciones

<SignatureBlock label="Importaciones">import { EventTarget, FormEvent, Link, NavLink, Outlet, Route, Router, Routes, VNode, WebError, computed, effect, loadWasm, mount, navigate, onCleanup, onMount, rawHtml, signal, useLocation, useParams } from "tyrus:web";</SignatureBlock>

## Elementos Exportados

| Elemento | Firma | Propósito |
|----------|-------|-----------|
| [`signal`](./signal.md) | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Crea un contenedor de estado reactivo granular. |
| [`computed`](./computed.md) | `<T>(fn: () => T) => Signal<T>` | Crea un valor reactivo derivado con seguimiento automático de dependencias. |
| [`effect`](./effect.md) | `(fn: () => void \| (() => void)) => void` | Ejecuta un efecto secundario que reacciona a cambios en señales. |
| [`onMount`](./lifecycle.md) | `<T>(fn: () => T) => void` | Programa una devolución de llamada de ciclo de vida tras el montaje en el DOM. |
| [`onCleanup`](./lifecycle.md) | `(fn: () => void) => void` | Registra un manejador de descarte para la limpieza del ámbito reactivo. |
| [`mount`](./mount.md) | `(selector: string, root: VNode) => void` | Monta un árbol de componentes virtual DOM en un elemento del navegador. |
| [`rawHtml`](./raw-html.md) | `(html: string) => VNode` | Produce un nodo de virtual DOM con marcado HTML sin escapar. |
| [`Router`](./router.md) | `(props: any, ...children: VNode[]) => VNode` | Contenedor de enrutamiento que rastrea la navegación del navegador. |
| [`Routes`](./router.md) | `(props: any, ...children: VNode[]) => VNode` | Conmutador reactivo que actualiza quirúrgicamente la vista activa. |
| [`Route`](./route.md) | `(props: RouteProps) => VNode` | Declara un patrón de ruta URL y su componente asociado. |
| [`Link`](./link.md) | `(props: LinkProps, ...children: VNode[]) => VNode` | Enlace de navegación en el cliente sin recarga de página. |
| [`NavLink`](./link.md) | `(props: NavLinkProps, ...children: VNode[]) => VNode` | Enlace reactivo que conmuta automáticamente la clase CSS activa. |
| [`Outlet`](./outlet.md) | `() => VNode` | Espacio reservado para renderizar rutas secundarias en diseños persistentes. |
| [`navigate`](./navigate.md) | `(to: string) => void` | Dispara transiciones de ruta en el cliente mediante código. |
| [`useParams`](./router-hooks.md) | `() => Signal<any>` | Devuelve una señal reactiva con los parámetros extraídos de la ruta activa. |
| [`useLocation`](./router-hooks.md) | `() => LocationInfo` | Devuelve descriptores de acceso para la ruta, búsqueda y hash de la URL. |
| [`loadWasm`](./wasm.md) | `(url: string) => Promise<unknown>` | Carga e instancia módulos WebAssembly con funciones exportadas limpias. |

## Conceptos Principales

- [CSS con Ámbito](./scoped-css.md): estilos de componentes sin configuración utilizando archivos `.css` complementarios.
- [WebAssembly](./wasm.md): compile y ejecute módulos `.wasm` nativos de alto rendimiento desde `src/wasm/`.
- [Virtual DOM (`VNode`)](./vnode.md): representación de nodos virtuales con inferencia de tipo automática del compilador.
- [Tipos y Errores](./types.md): interfaces estructuradas para propiedades de rutas, enlaces y errores.
