---
title: tyrus:web
description: Primitivas para aplicaciones web reactivas, montaje en el DOM y enrutamiento.
---

# tyrus:web

`tyrus:web` proporciona las primitivas esenciales para crear aplicaciones de página única (SPA) reactivas en Tyrus. Incluye reactividad fina basada en señales, conversión automática a Virtual DOM para plantillas nativas de JSX/HTML, CSS con ámbito por componente, un enrutador SPA declarativo e integración con WebAssembly.

## Importaciones

<SignatureBlock label="Importaciones">import { ErrorBoundary, ErrorBoundaryProps, DragEvent, EventTarget, FocusEvent, For, ForProps, VirtualFor, VirtualForProps, FormEvent, KeyboardEvent, Link, LinkProps, Match, MatchProps, MouseEvent, NavLink, NavLinkProps, Outlet, Portal, PortalProps, Route, RouteProps, Router, Routes, Show, ShowProps, Switch, SwitchProps, WebError, batch, clearInterval, clearStorage, clearTimeout, computed, effect, fetchJson, fetchText, getStorageItem, loadWasm, location, mount, navigate, onCleanup, onMount, onOnlineChange, params, patchJson, postJson, putJson, deleteJson, rawHtml, removeStorageItem, renderToString, resource, setInterval, setStorageItem, setTimeout, setTitle, setSignalValue, Signal, signal, startTransition, TouchEvent, Suspense, SuspenseProps, transition, untrack, windowScroll, windowSize } from "tyrus:web";</SignatureBlock>

## Elementos Exportados

| Elemento | Firma | Propósito |
|----------|-------|-----------|
| [`signal`](./signal.md) | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Crea un contenedor de estado reactivo granular. |
| [`setSignalValue`](./signal.md#almacenar-funciones-como-valores) | `<T>(setter: (value: T) => void, value: T) => void` | Almacena directamente un valor que sea una función, sin interpretarlo como actualizador. |
| [`computed`](./computed.md) | `<T>(fn: () => T) => Signal<T>` | Crea un valor reactivo derivado con seguimiento automático de dependencias. |
| [`effect`](./effect.md) | `(fn: () => void \| (() => void)) => void` | Ejecuta un efecto secundario que reacciona a cambios en señales. |
| [`batch`](./signal.md) | `<T>(fn: () => T) => T` | Suprime notificaciones intermedias y aplica actualizaciones de señales en lote. |
| [`untrack`](./signal.md#untrack) | `<T>(fn: () => T) => T` | Ejecuta una función leyendo señales sin registrar dependencias en el ámbito reactivo que la invoca. |
| [`createRoot`](./signal.md#createroot) | `<T>(fn: (dispose: () => void) => T) => T` | Crea una raiz de computo aislada con callback de descarte manual. |
| [`Show`](./types.md#showprops) | `(props: ShowProps) => VNode` | Renderizado condicional declarativo sin desmontar todo el árbol. |
| [`For`](./types.md#forprops) | `(props: ForProps) => VNode` | Renderizado de listas con reconciliación opcional por `keyBy`, ámbitos por elemento y fallback. |
| [`VirtualFor`](./virtual-for.md) | `(props: VirtualForProps) => VNode` | Renderiza una ventana de colección keyed con altura fija, margen adicional y contenedor accesible. |
| [`Switch`](./types.md#switchprops) | `(props?: SwitchProps) => VNode` | Contenedor condicional exclusivo que renderiza la primera rama coincidente. |
| [`Match`](./types.md#matchprops) | `(props: MatchProps) => VNode` | Rama condicional evaluada secuencialmente dentro de `<Switch>`. |
| [`ErrorBoundary`](./error-boundary.md) | `(props: ErrorBoundaryProps) => VNode` | Captura fallos de renderización, efectos, controladores de eventos y fetchers de recursos hijos, y muestra una interfaz de contingencia. |
| [`Suspense`](./suspense.md) | `(props: SuspenseProps) => VNode` | Coordina recursos y Promises devueltas por controladores de eventos, effects y callbacks `onMount` descendientes. |
| [`resource`](./suspense.md) | `<T>(fetcher: (signal: unknown) => Promise<T>) => [Resource<T>, () => void]` | Crea un recurso de datos reactivo asíncrono con estados pendiente, éxito y error, conserva el último valor durante la actualización y cancela solicitudes obsoletas o descartadas cuando es posible. |
| [`transition`](./transitions.md) | `() => [() => boolean, (fn: () => unknown) => Promise<void>]` | Sigue tareas simultáneas con una señal local de espera. |
| [`startTransition`](./transitions.md) | `(fn: () => unknown) => Promise<void>` | Sigue tareas simultáneas globalmente sin programar el renderizado. |
| [`renderToString`](./ssr.md) | `(vnode: VNode) => string` | Renderiza un árbol de componentes virtual DOM a una cadena HTML estática. |
| [`Portal`](./portal.md) | `(props?: PortalProps, ...children: VNode[]) => VNode` | Monta nodos de virtual DOM en un contenedor DOM de destino o en el document.body. |
| [`Dynamic`](./dynamic.md) | `(props: DynamicProps, ...children: VNode[]) => VNode` | Renderiza un componente o etiqueta decidida dinamicamente en tiempo de ejecucion. |
| [`onMount`](./lifecycle.md) | `<T>(fn: () => T) => void` | Programa una devolución de llamada de ciclo de vida tras el montaje en el DOM. |
| [`onOnlineChange`](./lifecycle.md) | `(callback: (online: boolean) => void) => () => void` | Se suscribe a cambios de conectividad del navegador con listeners compartidos y contexto del callback ligado al owner. |
| [Formularios](./forms.md) | `createForm` y `createFieldValidator` | Valores reactivos, validación, campos repetidos del formulario y estado de envío. |
| [`onCleanup`](./lifecycle.md) | `(fn: () => void) => void` | Registra un manejador de descarte para la limpieza del ámbito reactivo. |
| [`mount`](./mount.md) | `(selector: string, root: VNode) => () => void` | Monta un árbol de virtual DOM y devuelve una función idempotente para desmontarlo. |
| [`rawHtml`](./raw-html.md) | `(html: string) => VNode` | Produce un nodo de virtual DOM con marcado HTML sin escapar. |
| [`Router`](./router.md) | `(props: any, ...children: VNode[]) => VNode` | Contenedor de enrutamiento que rastrea la navegación del navegador. |
| [`Routes`](./router.md) | `(props: any, ...children: VNode[]) => VNode` | Conmutador reactivo que actualiza quirúrgicamente la vista activa. |
| [`Route`](./route.md) | `(props: RouteProps) => VNode` | Declara un patrón de ruta URL y su componente asociado. |
| [`Link`](./link.md) | `(props: LinkProps, ...children: VNode[]) => VNode` | Enlace de navegación en el cliente sin recarga de página. |
| [`NavLink`](./link.md) | `(props: NavLinkProps, ...children: VNode[]) => VNode` | Enlace reactivo que conmuta automáticamente la clase CSS activa. |
| [`Outlet`](./outlet.md) | `() => VNode` | Espacio reservado para renderizar rutas secundarias en diseños persistentes. |
| [`navigate`](./navigate.md) | `(to: string) => void` | Dispara transiciones de ruta en el cliente mediante código. |
| [`params`](./router-primitives.md) | `() => Signal<any>` | Devuelve una señal reactiva con los parámetros extraídos de la ruta activa. |
| [`location`](./router-primitives.md) | `() => LocationInfo` | Devuelve descriptores de acceso para la ruta, búsqueda y hash de la URL. |
| [`fetchJson`](./index.md) | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Realiza una solicitud HTTP GET en el navegador y devuelve el JSON analizado o un error estructurado. |
| [`postJson`](./index.md) | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Realiza una solicitud HTTP POST con cuerpo JSON y devuelve el JSON analizado o un error estructurado. |
| `putJson` / `patchJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Realiza una solicitud HTTP PUT o PATCH y devuelve el JSON analizado o un error estructurado. |
| `deleteJson` | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Realiza una solicitud HTTP DELETE y devuelve el JSON analizado o un error estructurado. |
| `fetchText` | `(url: string, signal?: unknown) => Promise<Result<string, WebError>>` | Realiza una solicitud HTTP y devuelve el texto o un error estructurado. |
| [`setTitle`](./lifecycle.md) | `(title: string) => void` | Actualiza el título de la pestaña del documento en el navegador. |
| [`getStorageItem`](./lifecycle.md) | `(key: string) => string?` | Lee un elemento de localStorage del navegador. |
| [`setStorageItem`](./lifecycle.md) | `(key: string, value: string) => void` | Guarda un par clave-valor en localStorage del navegador. |
| [`removeStorageItem`](./lifecycle.md) | `(key: string) => void` | Elimina una clave de localStorage del navegador. |
| [`clearStorage`](./lifecycle.md) | `() => void` | Limpia todas las entradas almacenadas en localStorage. |
| [`getSessionItem`](./lifecycle.md) | `(key: string) => string?` | Lee un elemento de sessionStorage del navegador. |
| [`setSessionItem`](./lifecycle.md) | `(key: string, value: string) => void` | Guarda un par clave-valor en sessionStorage del navegador. |
| [`removeSessionItem`](./lifecycle.md) | `(key: string) => void` | Elimina una clave de sessionStorage del navegador. |
| [`clearSession`](./lifecycle.md) | `() => void` | Limpia todas las entradas almacenadas en sessionStorage. |
| [`getCookie`](./lifecycle.md) | `(name: string) => string?` | Lee el valor de una cookie desde document.cookie. |
| [`setCookie`](./lifecycle.md) | `(name: string, value: string) => void` | Escribe una cookie en document.cookie. |
| [`removeCookie`](./lifecycle.md) | `(name: string) => void` | Elimina una cookie de document.cookie. |
| [`clipboardWriteText`](./lifecycle.md) | `(text: string) => Promise<void>` | Escribe texto de forma asíncrona en el portapapeles. |
| [`clipboardReadText`](./lifecycle.md) | `() => Promise<string>` | Lee texto de forma asíncrona desde el portapapeles. |
| [`requestAnimationFrame`](./lifecycle.md) | `(fn: () => void) => i32` | Programa una función de retorno antes del siguiente repintado. |
| [`cancelAnimationFrame`](./lifecycle.md) | `(id: i32) => void` | Cancela una solicitud de fotograma de animación. |
| [`performanceNow`](./lifecycle.md) | `() => f64` | Devuelve una marca de tiempo de alta resolución en milisegundos. |
| [`scrollTo`](./lifecycle.md) | `(x: i32, y: i32) => void` | Desplaza la ventana a coordenadas específicas. |
| [`scrollBy`](./lifecycle.md) | `(x: i32, y: i32) => void` | Desplaza el documento en la ventana la cantidad indicada. |
| [`isOnline`](./lifecycle.md) | `() => boolean` | Devuelve true si el navegador tiene conectividad de red. |
| [`vibrate`](./lifecycle.md) | `(durationMs: i32) => boolean` | Hace vibrar el dispositivo cuando está soportado. |
| [`prefersColorScheme`](./lifecycle.md) | `() => string` | Devuelve la preferencia de tema del sistema operativo. |
| [`prefersReducedMotion`](./lifecycle.md) | `() => boolean` | Comprueba si se solicita reducción de movimiento. |
| [`setCssVariable`](./lifecycle.md) | `(name: string, value: string) => void` | Establece variable CSS en la raíz del documento. |
| [`getCssVariable`](./lifecycle.md) | `(name: string) => string` | Lee el valor computado de una variable CSS. |
| [`requestFullscreen`](./lifecycle.md) | `() => Promise<void>` | Solicita modo de pantalla completa. |
| [`exitFullscreen`](./lifecycle.md) | `() => Promise<void>` | Sale del modo de pantalla completa. |
| [`isFullscreen`](./lifecycle.md) | `() => boolean` | Devuelve true si está en pantalla completa. |
| [`requestIdleCallback`](./lifecycle.md) | `(fn: () => void) => i32` | Programa tarea durante inactividad de la UI. |
| [`cancelIdleCallback`](./lifecycle.md) | `(id: i32) => void` | Cancela tarea inactiva programada. |
| [`speak`](./lifecycle.md) | `(text: string) => void` | Sintetiza voz a partir de texto. |
| [`cancelSpeech`](./lifecycle.md) | `() => void` | Cancela reproducción de voz activa. |
| [`share`](./lifecycle.md) | `(title: string, text: string, url: string) => Promise<void>` | Abre el diálogo nativo para compartir. |
| [`canShare`](./lifecycle.md) | `() => boolean` | Comprueba compatibilidad con compartir nativo. |
| [`requestNotificationPermission`](./lifecycle.md) | `() => Promise<string>` | Solicita permiso para notificaciones del sistema. |
| [`showNotification`](./lifecycle.md) | `(title: string, body: string) => void` | Muestra una notificación en el sistema operativo. |
| [`setAppBadge`](./lifecycle.md) | `(count: i32) => Promise<void>` | Establece contador numérico en el icono de la app. |
| [`clearAppBadge`](./lifecycle.md) | `() => Promise<void>` | Borra el contador del icono de la aplicación. |
| [`windowWidth`](./lifecycle.md) | `() => i32` | Devuelve el ancho interno de la ventana en píxeles. |
| [`windowHeight`](./lifecycle.md) | `() => i32` | Devuelve la altura interna de la ventana en píxeles. |
| [`windowSize`](./lifecycle.md#dimensiones-reactivas-de-la-ventana) | `() => [() => i32, () => i32]` | Devuelve el ancho y alto reactivos de la ventana, compartiendo un listener de redimensionamiento entre owners activos. |
| [`windowScrollX`](./lifecycle.md) | `() => i32` | Devuelve la coordenada horizontal de desplazamiento. |
| [`windowScrollY`](./lifecycle.md) | `() => i32` | Devuelve la coordenada vertical actual de desplazamiento. |
| [`windowScroll`](./lifecycle.md#dimensiones-reactivas-de-la-ventana) | `() => [() => i32, () => i32]` | Devuelve coordenadas reactivas de desplazamiento horizontal y vertical, compartiendo un listener entre owners activos. |
| [`getCurrentPosition`](./lifecycle.md) | `() => Promise<GeoPosition>` | Obtiene coordenadas geográficas actuales. |
| [`getBattery`](./lifecycle.md) | `() => Promise<BatteryInfo>` | Devuelve telemetría de batería del dispositivo. |
| [`requestWakeLock`](./lifecycle.md) | `() => Promise<boolean>` | Impide que la pantalla del dispositivo se apague. |
| [`releaseWakeLock`](./lifecycle.md) | `() => Promise<void>` | Libera el bloqueo de pantalla del dispositivo. |
| [`broadcastPost`](./lifecycle.md) | `(channel: string, message: string) => void` | Transmite mensaje entre pestañas del navegador. |
| [`broadcastSubscribe`](./lifecycle.md) | `(channel: string, handler: (message: string) => void) => () => void` | Se suscribe a mensajes de broadcast entre pestañas. |
| [`registerServiceWorker`](./lifecycle.md) | `(scriptUrl: string) => Promise<boolean>` | Registra Service Worker para soporte offline. |
| [`unregisterServiceWorker`](./lifecycle.md) | `() => Promise<boolean>` | Elimina el Service Worker activo. |
| [`announce`](./lifecycle.md) | `(message: string) => void` | Inyecta mensaje en región viva ARIA. |
| [`createIntersectionObserver`](./lifecycle.md) | `(selector: string, callback: (isIntersecting: boolean) => void) => () => void` | Observa intersección de elemento en el viewport. |
| [`createResizeObserver`](./lifecycle.md) | `(selector: string, callback: (width: i32, height: i32) => void) => () => void` | Observa cambios de tamaño de elemento. |
| [`loadWasm`](./wasm.md) | `(url: string) => Promise<unknown>` | Carga e instancia módulos WebAssembly con funciones exportadas limpias. |

## Conceptos Principales

- [CSS con Ámbito](./scoped-css.md): estilos de componentes sin configuración utilizando archivos `.css` complementarios.
- [WebAssembly](./wasm.md): compile y ejecute módulos `.wasm` nativos de alto rendimiento desde `src/wasm/`.
- [Virtual DOM (`VNode`)](./vnode.md): representación de nodos virtuales con inferencia de tipo automática del compilador.
- [Tipos y Errores](./types.md): interfaces estructuradas para propiedades de rutas, enlaces y errores.

## Variables de Entorno en el Navegador

Los bundles del navegador son archivos públicos. Una compilación web inserta como literales JavaScript solo las variables declaradas en `security.envFile` cuyos nombres comienzan con `TYRUS_PUBLIC_`; nunca coloques credenciales, claves de firma ni tokens privados bajo este prefijo. El entorno de compilación tiene prioridad sobre el valor del archivo env, salvo cuando está habilitado `security.envSealed`, igual que en el runtime nativo. Los valores se interpretan según el `@type` declarado y se validan antes de emitirse. Accede a ellos con `process.env.TYRUS_PUBLIC_API_URL`. El acceso a una variable privada o al objeto `process.env` completo detiene la compilación web para impedir que los valores privados se filtren silenciosamente al código del navegador. Trata cada valor `TYRUS_PUBLIC_*` como visible para quien descargue el bundle.

```env
# @type(string)
TYRUS_PUBLIC_API_URL=https://api.example.com
```

```tyrus
const apiUrl: string = process.env.TYRUS_PUBLIC_API_URL;
```

## Manejo de Resultados JSON

Todos los helpers HTTP (`fetchJson`, `postJson`, `putJson`, `patchJson`, `deleteJson` y `fetchText`) se resuelven con `Ok(value)` si tienen éxito o con `Err(WebError)` si falla la solicitud, el estado HTTP, la cancelación, la serialización o la lectura del cuerpo. Maneja el error con `onfail`; el tipo genérico describe la forma JSON esperada, pero no valida el esquema en tiempo de ejecución.

```tyrus
import { WebError, fetchJson, signal } from "tyrus:web";

interface Post {
    id: usize;
    title: string;
}

async function loadPosts(): Promise<void> {
    let [failureCode, setFailureCode] = signal<string>("");
    const posts: Post[] = await fetchJson<Post[]>("/api/posts") onfail {
        setFailureCode(posts.code);
        return;
    };
}
```

`WebError.code` es estable y sirve para la lógica del programa. Los prefijos son `FETCH`, `POST`, `PUT`, `PATCH`, `DELETE` y `TEXT`; cada método usa códigos de solicitud, HTTP y lectura apropiados, y los métodos con cuerpo también pueden devolver `*_SERIALIZE`.

## Metadatos de Build

`tyrus build` también escribe `target/web/module-graph.json` y `dist/module-graph.json`. Este archivo determinista de inspección registra módulos Tyrus, imports estáticos resueltos, imports solo de tipo, el intervalo de cada módulo en el programa aplanado y los símbolos exportados del compilador. Permite que las herramientas consulten el origen de los módulos; no contiene chunks ejecutables ni habilita imports dinámicos.
