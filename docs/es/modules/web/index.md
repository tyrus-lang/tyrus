---
title: tyrus:web
description: Primitivas para aplicaciones web reactivas, montaje en el DOM y enrutamiento.
---

# tyrus:web

`tyrus:web` proporciona las primitivas esenciales para crear aplicaciones de página única (SPA) reactivas en Tyrus. Incluye reactividad fina basada en señales, conversión automática a Virtual DOM para plantillas nativas de JSX/HTML, CSS con ámbito por componente, un enrutador SPA declarativo e integración con WebAssembly.

## Importaciones

<SignatureBlock label="Importaciones">import { ErrorBoundary, ErrorBoundaryProps, DragEvent, EventTarget, FocusEvent, For, ForProps, VirtualFor, VirtualForProps, FormEvent, KeyboardEvent, Link, LinkProps, Match, MatchProps, MouseEvent, NavLink, NavLinkProps, Outlet, Portal, PortalProps, Route, RouteProps, Router, Routes, Show, ShowProps, Switch, SwitchProps, SafeHtml, WebError, batch, clearInterval, clearStorage, clearTimeout, copyElementText, clipboardWriteBlob, copyToClipboard, escapeHtmlToSafeHtml, computed, createTask, effect, fetchJson, fetchText, getStorageItem, loadWasm, location, mount, navigate, onCleanup, onMount, onOnlineChange, params, patchJson, queryPermission, postJson, putJson, deleteJson, unsafeRawHtml, removeStorageItem, readFromClipboard, requestNotificationPermission, renderToString, resource, setInterval, setStorageItem, setTimeout, setTitle, setSignalValue, Signal, signal, startTransition, TouchEvent, Suspense, SuspenseProps, Task, TaskHandle, transition, untrack, windowScroll, windowSize } from "tyrus:web";</SignatureBlock>

## Elementos Exportados

| Elemento | Firma | Propósito |
|----------|-------|-----------|
| [`signal`](./signal.md) | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Crea un contenedor de estado reactivo granular. |
| [`setSignalValue`](./signal.md#almacenar-funciones-como-valores) | `<T>(setter: (value: T) => void, value: T) => void` | Almacena directamente un valor que sea una función, sin interpretarlo como actualizador. |
| [`computed`](./computed.md) | `<T>(fn: () => T) => Signal<T>` | Crea un valor reactivo derivado con seguimiento automático de dependencias. |
| [`effect`](./effect.md) | `(fn: () => void \| (() => void)) => void` | Ejecuta un efecto secundario que reacciona a cambios en señales. |
| [`batch`](./signal.md) | `<T>(fn: () => T) => T` | Suprime notificaciones intermedias y aplica actualizaciones de señales en lote. |
| [`untrack`](./signal.md#untrack) | `<T>(fn: () => T) => T` | Ejecuta una función leyendo señales sin registrar dependencias en el ámbito reactivo que la invoca. |
| [`createRoot`](./signal.md#createroot) | `<T>(fn: (dispose: () => void, registerCleanup: (cleanup: () => void) => void) => T) => T` | Crea una raíz de computación aislada con descarte y registro de limpiezas asociadas al owner. |
| [`Show`](./types/showprops.md) | `(props: ShowProps) => VNode` | Renderizado condicional declarativo sin desmontar todo el árbol. |
| [`For`](./for.md) | `(props: ForProps) => VNode` | Renderizado de listas con reconciliación opcional por `keyBy`, ámbitos por elemento y fallback. |
| [`VirtualFor`](./virtual-for.md) | `(props: VirtualForProps) => VNode` | Renderiza una ventana de colección keyed con altura fija, margen adicional y contenedor accesible. |
| [`Switch`](./types/switchprops.md) | `(props?: SwitchProps) => VNode` | Contenedor condicional exclusivo que renderiza la primera rama coincidente. |
| [`Match`](./types/matchprops.md) | `(props: MatchProps) => VNode` | Rama condicional evaluada secuencialmente dentro de `<Switch>`. |
| [`ErrorBoundary`](./error-boundary.md) | `(props: ErrorBoundaryProps) => VNode` | Captura fallos de renderización, efectos, controladores de eventos y fetchers de recursos hijos, y muestra una interfaz de contingencia. |
| [`Suspense`](./suspense.md) | `(props: SuspenseProps) => VNode` | Coordina recursos y Promises devueltas por controladores de eventos, effects y callbacks `onMount` descendientes. |
| [`Task`](./tasks.md) | (props: { task: TaskHandle<T, E>; autoRun?: boolean }) => VNode | Ejecuta una tarea vinculada al owner y la cancela cuando se descarta el owner del componente. |
| [Diagnósticos de accesibilidad](./accessibility.md) | Advertencias del compilador y del Language Server | Comprueba nombres accesibles comunes, referencias locales a IDs y alternativas de teclado para interacciones JSX. |
| [`resource`](./suspense.md) | `<T>(fetcher: (signal: unknown) => Promise<T>, initial?: T) => [Resource<T>, () => void]` | Crea un recurso de datos reactivo asíncrono con estados pendiente, éxito, error y cancelado, conserva el último valor durante la actualización y ofrece cancelación explícita. |
| [`createTask`](./tasks.md) | <T, E>(work: (signal: unknown) => Promise<Result<T, E>>, concurrency?: string) => TaskHandle<T, E> | Crea una tarea repetible con estados Result tipados y concurrencia latest, parallel o queue. |
| [`transition`](./transitions.md) | `() => [() => boolean, (fn: () => unknown) => Promise<void>]` | Sigue tareas simultáneas con una señal local de espera. |
| [`startTransition`](./transitions.md) | `(fn: () => unknown) => Promise<void>` | Cede una tarea de timer del navegador antes del callback y sigue tareas simultáneas globalmente. |
| [`renderToString`](./ssr.md) | `(vnode: VNode) => string` | Serializa sincrónicamente un árbol virtual DOM a HTML estático; no ofrece gestión de solicitudes del servidor ni hidratación. |
| [`Portal`](./portal.md) | `(props?: PortalProps, ...children: VNode[]) => VNode` | Monta nodos de virtual DOM en un contenedor DOM de destino o en el document.body. |
| [`Dynamic`](./dynamic.md) | `(props: DynamicProps, ...children: VNode[]) => VNode` | Renderiza un componente o etiqueta decidida dinamicamente en tiempo de ejecucion. |
| [`onMount`](./lifecycle.md) | `<T>(fn: () => T) => void` | Programa una devolución de llamada de ciclo de vida tras el montaje en el DOM. |
| [`onOnlineChange`](./lifecycle.md) | `(callback: (online: boolean) => void) => () => void` | Se suscribe a cambios de conectividad del navegador con listeners compartidos y contexto del callback ligado al owner. |
| [Formularios](./forms.md) | `createForm` y `createFieldValidator` | Valores reactivos, validación, campos repetidos del formulario y estado de envío. |
| [`onCleanup`](./lifecycle.md) | `(fn: () => void) => void` | Registra un manejador de descarte para la limpieza del ámbito reactivo. |
| [`mount`](./mount.md) | `(selector: string, root: VNode) => () => void` | Monta un árbol de virtual DOM y devuelve una función idempotente para desmontarlo. |
| [`unsafeRawHtml`](./raw-html.md) | `(html: SafeHtml) => VNode` | Produce un nodo de virtual DOM con HTML sin escapar a partir de un valor seguro opaco. |
| [`sanitizeHtml`](./raw-html.md) | `(html: string) => SafeHtml` | Sanitiza el marcado HTML y devuelve el tipo opaco `SafeHtml`. |
| [`escapeHtmlToSafeHtml`](./raw-html.md) | `(text: string) => SafeHtml` | Escapa el texto y lo devuelve como `SafeHtml` opaco para el límite de HTML sin escapar. |
| [`Router`](./router.md) | `(props: any, ...children: VNode[]) => VNode` | Contenedor de enrutamiento que rastrea la navegación del navegador. |
| [`Routes`](./router.md) | `(props: any, ...children: VNode[]) => VNode` | Conmutador reactivo que actualiza quirúrgicamente la vista activa. |
| [`Route`](./route.md) | `(props: RouteProps) => VNode` | Declara un patrón de ruta URL y su componente asociado. |
| [`Link`](./link.md) | `(props: LinkProps, ...children: VNode[]) => VNode` | Enlace de navegación en el cliente sin recarga de página. |
| [`NavLink`](./link.md) | `(props: NavLinkProps, ...children: VNode[]) => VNode` | Enlace reactivo que conmuta automáticamente la clase CSS activa. |
| [`Outlet`](./outlet.md) | `() => VNode` | Espacio reservado para renderizar rutas secundarias en diseños persistentes. |
| [`navigate`](./navigate.md) | `(to: string) => void` | Dispara transiciones de ruta en el cliente mediante código. |
| [`params`](./router-primitives.md) | `() => Record<string, string>` | Devuelve una vista reactiva de los parámetros extraídos de la ruta activa. |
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
| [`clipboardWriteText`](./lifecycle.md) | `(text: string) => Promise<Result<void, WebError>>` | Escribe texto en el portapapeles y devuelve errores estructurados del navegador. |
| [`clipboardReadText`](./lifecycle.md) | `() => Promise<Result<string, WebError>>` | Lee texto del portapapeles y devuelve errores estructurados del navegador. |
| [`copyToClipboard`](./lifecycle.md) | `(text: string) => Promise<Result<boolean, WebError>>` | Escribe texto en el portapapeles y devuelve errores estructurados si el navegador no lo admite, el contexto no es seguro, se deniega el permiso, se cancela o falla la operación. |
| [`readFromClipboard`](./lifecycle.md) | `() => Promise<Result<string, WebError>>` | Lee texto del portapapeles y devuelve errores estructurados si el navegador no lo admite, el contexto no es seguro, se deniega el permiso, se cancela o falla la operación. |
| [`copyElementText`](./lifecycle.md) | `(selector: string) => Promise<Result<boolean, WebError>>` | Copia el texto de un elemento y devuelve errores estructurados de selector, seguridad, permisos y navegador. |
| [`clipboardWriteBlob`](./lifecycle.md) | `(blobData: string, mimeType: string) => Promise<Result<boolean, WebError>>` | Escribe contenido enriquecido en el portapapeles y devuelve errores estructurados de compatibilidad, seguridad, permisos y navegador. |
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
| [`requestFullscreen`](./lifecycle.md) | `() => Promise<Result<void, WebError>>` | Solicita el modo de pantalla completa e informa de API no compatible, contexto inseguro, cancelación o fallos del navegador. |
| [`exitFullscreen`](./lifecycle.md) | `() => Promise<Result<void, WebError>>` | Sale del modo de pantalla completa e informa de API no compatible o fallos del navegador. |
| [`isFullscreen`](./lifecycle.md) | `() => boolean` | Devuelve true si está en pantalla completa. |
| [`requestIdleCallback`](./lifecycle.md) | `(fn: () => void) => i32` | Programa tarea durante inactividad de la UI. |
| [`cancelIdleCallback`](./lifecycle.md) | `(id: i32) => void` | Cancela tarea inactiva programada. |
| [`speak`](./lifecycle.md) | `(text: string) => void` | Sintetiza voz a partir de texto. |
| [`cancelSpeech`](./lifecycle.md) | `() => void` | Cancela reproducción de voz activa. |
| [`share`](./lifecycle.md) | `(title: string, text: string, url: string) => Promise<Result<void, WebError>>` | Abre el uso compartido nativo y devuelve errores estructurados de compatibilidad, contexto inseguro, cancelación, permiso o navegador. |
| [`canShare`](./lifecycle.md) | `() => boolean` | Comprueba compatibilidad con compartir nativo. |
| [`requestNotificationPermission`](./lifecycle.md) | `() => Promise<Result<string, WebError>>` | Solicita permiso para notificaciones del sistema e informa de fallos del navegador con códigos estables. |
| [`queryPermission`](./lifecycle.md) | `(name: string) => Promise<Result<string, WebError>>` | Consulta el estado de un permiso del navegador e informa de API incompatibles o fallos de consulta con códigos estables. |
| [`showNotification`](./lifecycle.md) | `(title: string, body: string) => void` | Muestra una notificación en el sistema operativo. |
| [`setAppBadge`](./lifecycle.md) | `(count: i32) => Promise<Result<void, WebError>>` | Establece el indicador del icono de la aplicación o devuelve errores estructurados de compatibilidad, seguridad y navegador. |
| [`clearAppBadge`](./lifecycle.md) | `() => Promise<Result<void, WebError>>` | Borra el indicador del icono de la aplicación o devuelve errores estructurados de compatibilidad, seguridad y navegador. |
| [`windowWidth`](./lifecycle.md) | `() => i32` | Devuelve el ancho interno de la ventana en píxeles. |
| [`windowHeight`](./lifecycle.md) | `() => i32` | Devuelve la altura interna de la ventana en píxeles. |
| [`windowSize`](./lifecycle.md#dimensiones-reactivas-de-la-ventana) | `() => [() => i32, () => i32]` | Devuelve el ancho y alto reactivos de la ventana, compartiendo un listener de redimensionamiento entre owners activos. |
| [`windowScrollX`](./lifecycle.md) | `() => i32` | Devuelve la coordenada horizontal de desplazamiento. |
| [`windowScrollY`](./lifecycle.md) | `() => i32` | Devuelve la coordenada vertical actual de desplazamiento. |
| [`windowScroll`](./lifecycle.md#dimensiones-reactivas-de-la-ventana) | `() => [() => i32, () => i32]` | Devuelve coordenadas reactivas de desplazamiento horizontal y vertical, compartiendo un listener entre owners activos. |
| [`getCurrentPosition`](./lifecycle.md) | `() => Promise<Result<GeoPosition, WebError>>` | Obtiene la posición geográfica actual o devuelve un error estructurado del navegador. |
| [`getBattery`](./lifecycle.md) | `() => Promise<Result<BatteryInfo, WebError>>` | Devuelve el estado de la batería o un error estructurado de compatibilidad/lectura. |
| [`requestWakeLock`](./lifecycle.md) | `() => Promise<Result<boolean, WebError>>` | Solicita un bloqueo de pantalla e informa de fallos de compatibilidad, contexto inseguro, permiso o cancelación. |
| [`releaseWakeLock`](./lifecycle.md) | `() => Promise<Result<void, WebError>>` | Libera un bloqueo de pantalla activo e informa de errores de liberación. |
| [`broadcastPost`](./lifecycle.md) | `(channel: string, message: string) => void` | Transmite mensaje entre pestañas del navegador. |
| [`broadcastSubscribe`](./lifecycle.md) | `(channel: string, handler: (message: string) => void) => () => void` | Se suscribe a mensajes de broadcast entre pestañas. |
| [`registerServiceWorker`](./lifecycle.md) | `(scriptUrl: string) => Promise<Result<void, WebError>>` | Registra un Service Worker o devuelve un error estructurado del navegador; el funcionamiento sin conexión depende de la implementación del worker. |
| [`unregisterServiceWorker`](./lifecycle.md) | `() => Promise<Result<boolean, WebError>>` | Elimina el registro del Service Worker e informa de fallos de consulta o eliminación. |
| [`announce`](./lifecycle.md) | `(message: string) => void` | Inyecta mensaje en región viva ARIA. |
| [`createIntersectionObserver`](./lifecycle.md) | `(selector: string, callback: (isIntersecting: boolean) => void) => () => void` | Observa intersección de elemento en el viewport. |
| [`createResizeObserver`](./lifecycle.md) | `(selector: string, callback: (width: i32, height: i32) => void) => () => void` | Observa cambios de tamaño de elemento. |
| [`loadWasm`](./wasm.md) | `<T>(url: string, imports?: unknown) => Promise<Result<T, WebError>>` | Carga e instancia un módulo WebAssembly y devuelve los fallos recuperables como `WebError`. |

## Conceptos Principales

- [CSS con Ámbito](./scoped-css.md): estilos de componentes sin configuración utilizando archivos `.css` complementarios.
- [WebAssembly](./wasm.md): compile y ejecute módulos `.wasm` nativos de alto rendimiento desde `src/wasm/`.
- [Virtual DOM (`VNode`)](./vnode.md): representación de nodos virtuales con inferencia de tipo automática del compilador.
- [Tipos y Errores](./types.md): interfaces estructuradas para propiedades de rutas, enlaces y errores.

## Integración con Tailwind CSS

Establece `project.target` en `web` y `css.tailwind` en `true` en `tyrus.json`. Tyrus sigue aceptando la antigua clave raíz `tailwind` en proyectos existentes, pero las nuevas configuraciones deben usar `css.tailwind`. `tyrus new --target web` pregunta si se debe activar esta opción y prepara la CLI standalone oficial de Tailwind CSS 4.3.5; activarla manualmente prepara la CLI antes del siguiente `tyrus build` o `tyrus dev`. El ejecutable se guarda en la caché del usuario y su SHA-256 se comprueba con el checksum de la versión antes de instalarlo. Si la preparación falla, Tyrus informa del error y vuelve a intentarlo después de cinco segundos hasta que tenga éxito o detengas el proceso con Ctrl+C. Los builds web ejecutan Tailwind para analizar los archivos `.tyr` y `index.html`, y luego combinan el resultado con la hoja de estilos de la aplicación. El CSS de los componentes sigue aislado por Tyrus mediante selectores `data-tyr`. Durante `tyrus dev`, los cambios en `app.js`, incluidas las clases Tailwind modificadas en archivos `.tyr`, recargan la página automáticamente; los cambios solo en `app.css` actualizan el enlace de la hoja de estilos sin recargar la página. Si no hay un enlace coincidente, Tyrus recarga la página. La página comprueba los cambios una vez por segundo y se detiene mientras su pestaña está oculta, volviendo a comprobar en cuanto la pestaña vuelve a ser visible.

```json
{
  "project": { "target": "web" },
  "css": { "tailwind": true }
}
```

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

## Propiedad reactiva

Un componente funcional es propietario del subárbol renderizado y lo descarta cuando se elimina la rama o la ruta. Un effect es propietario de sus suscripciones y de la limpieza de cada ejecución; un valor computed se descarta junto con el owner donde se creó. Un resource aborta la solicitud activa cuando se descarta ese owner. Los listeners DOM y helpers del navegador que documentan soporte para owners registran su disposer en el owner activo; llama directamente al disposer devuelto cuando el trabajo deba terminar antes. Los owners y disposers son idempotentes.

## Inspector de desarrollo

Cuando un proyecto web se ejecuta con `tyrus dev`, el navegador recibe un inspector reactivo disponible solo durante el desarrollo. Ábrelo con `Alt+Shift+Y` para inspeccionar signals, valores computed, effects activos, resources, owners, IDs de dependencias y la línea de tiempo reciente de eventos. Los filtros incluyen componente, ruta, tipo de nodo y búsqueda de texto. Los registros de signals y effects apuntan al archivo, línea y columna de Tyrus mediante source maps de desarrollo del bundle principal y los chunks lazy; la ubicación corresponde al statement emitido más cercano. El contenido de las cadenas y los valores de objetos se ocultan, la línea de tiempo en memoria se limita a 500 eventos y no se envían datos de depuración fuera del navegador. Selecciona **Open separate window** para mover el inspector a un panel de desarrollo a pantalla completa y dejar libre el área de la aplicación; el panel lee la instantánea de la ventana de la aplicación en el mismo origen.

## Metadatos de Build

`tyrus build` escribe `target/web/module-graph.json` y `dist/module-graph.json`. El manifiesto registra módulos Tyrus, imports estáticos resueltos, imports solo de tipo, el intervalo de cada módulo en el programa aplanado, símbolos exportados por el compilador y chunks de ruta con sus hojas de estilo con ámbito. Los exports de módulos importados usados como valores `component` de rutas se emiten en chunks JavaScript separados y se cargan en la primera renderización; los módulos compartidos y el runtime permanecen en `app.js`. Un estado de carga y un botón para reintentar gestionan la descarga. `Link` y `NavLink` aceptan `prefetch={true}` para cargar la ruta correspondiente al pasar el puntero o al recibir foco del teclado; está desactivado de forma predeterminada y comparte cargas en curso con la navegación. Los componentes inline y las rutas con `element` permanecen en el bundle inicial.

## Publicación

El manifiesto versión 3 permanece en `dist/module-graph.json`; `dynamicImports` relaciona la entrada `app.js` con los módulos de ruta, y `lazyChunks` registra cada chunk, export y hoja de estilos opcional. Los nombres de los chunks JavaScript y CSS incluyen huellas del contenido, por lo que un host estático puede almacenar esos archivos como inmutables; mantén `app.js`, `app.css` y el manifiesto sujetos a revalidación para que una nueva compilación pueda apuntar a los nombres actuales de los chunks. Las referencias generadas a la entrada y a los chunks son relativas, así que la salida puede ubicarse bajo un subdirectorio de URL cuando el host conserve la estructura `app.js` y `chunks/`. Tyrus no genera un service worker ni una caché sin conexión, y todavía no ofrece una configuración de ruta base.

## Builds de producción

`tyrus build --release` compila el programa nativo con optimizaciones de release y escribe JavaScript compacto en `dist/app.js` y en cada chunk de ruta; cuando la aplicación genera CSS, también se compacta `dist/app.css`. El build elimina comentarios JavaScript y espacios innecesarios, y conserva los límites de línea, las cadenas, las expresiones regulares y el contenido de los template literals. No renombra identificadores ni aplica tree shaking.
