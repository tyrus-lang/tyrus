---
title: Tipos de tyrus:web
description: Tipos y representaciones de errores exportados por tyrus:web.
---

# Tipos de tyrus:web

::: tip Los tipos deben importarse por nombre
Como en otros módulos nativos de Tyrus, una interfaz exportada debe importarse por nombre cuando se escribe en una anotación de tipo. El tipo de retorno de los componentes JSX se infiere, por lo que no es necesario importar `VNode` solo para anotar un componente.
:::

## Índice de tipos

| Tipo | Descripción |
|------|-------------|
| [`VNode`](#vnode) | Tipo opaco de nodo JSX; el tipo de retorno de los componentes se infiere. |
| [`Signal`](#signal) | Tipo genérico del valor reactivo devuelto por `signal`. |
| [`RouteProps`](#routeprops) | Patrón de ruta, vista renderizada y parámetros de ruta. |
| [`LinkProps`](#linkprops) | Destino y comportamiento de clic de `Link`. |
| [`NavLinkProps`](#navlinkprops) | Destino y clase activa de `NavLink`. |
| [`EventTarget`](#eventtarget) | Valor y estado marcado expuestos por eventos web. |
| [`FormEvent`](#formevent) | Destino y métodos de control de eventos de formulario. |
| [`MouseEvent`](#mouseevent) | Coordenadas y métodos de control de eventos del ratón. |
| [`KeyboardEvent`](#keyboardevent) | Identidad de tecla y métodos de control de eventos de teclado. |
| [`DragEvent`](#dragevent) | Coordenadas del puntero durante el arrastre. |
| [`TouchEvent`](#touchevent) | Cantidad de puntos de contacto activos. |
| [`FocusEvent`](#focusevent) | Indica si el destino tiene el foco. |
| [`ShowProps`](#showprops) | Condición y contenido alternativo de `<Show>`. |
| [`For`](#for) | Elementos y contenido alternativo de `<For>`. |
| [`SwitchProps`](#switchprops) | Contenido alternativo de `<Switch>`. |
| [`MatchProps`](#matchprops) | Condición de una rama `<Match>`. |
| [`ErrorBoundaryProps`](#errorboundaryprops) | Interfaz alternativa o callback de recuperación de `<ErrorBoundary>`. |
| [`WebError`](#weberror) | Código estable y mensaje legible de fallos del runtime web. |
| [`SuspenseProps`](#suspenseprops) | Contenido alternativo para recursos asíncronos pendientes. |
| [`Resource`](#resource) | Datos reactivos asíncronos con estado de carga y error. |
| [`PortalProps`](#portalprops) | Elemento o selector de destino para `<Portal>`. |
| [`DynamicProps`](#dynamicprops) | Componente o etiqueta seleccionados por `<Dynamic>`. |
| [`GeoPosition`](#geoposition) | Latitud, longitud y precisión de geolocalización. |
| [`BatteryInfo`](#batteryinfo) | Carga de batería e información sobre el tiempo de carga. |
| [`ScreenInfo`](#screeninfo) | Dimensiones de pantalla y profundidad de color. |
| [`NetworkInfo`](#networkinfo) | Tipo de conexión efectivo, ancho de banda, latencia y ahorro de datos. |
| [`StorageEstimate`](#storageestimate) | Cuota de almacenamiento del origen y uso actual. |
| [`DomRect`](#domrect) | Límites del elemento en relación con el área visible. |
| [`VirtualForProps`](#virtualforprops) | Ventana de altura fija, clave estable y opciones del contenedor de `<VirtualFor>`. |
| [`VirtualWindow`](#virtualwindow) | Rango de elementos visibles y desplazamientos de diseño de la virtualización. |

## VNode

`VNode` representa un elemento, fragmento o valor de retorno de componente de virtual DOM. Consulte la documentación dedicada de [`VNode`](./vnode.md) para más detalles sobre su ciclo de vida.



<!-- @include: ../../../.fragments/modules/web/types/vnode.md -->
## Signal

`Signal<T>` es el tipo del getter reactivo devuelto por `signal`. Al llamarlo, se lee el valor actual y se suscribe la computación reactiva activa.



<!-- @include: ../../../.fragments/modules/web/types/signal.md -->
## RouteProps

Propiedades que se pasan a [`Route`](./route.md) y se reciben en los componentes de página:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `path` | `string` | El patrón de URL a coincidir. |
| `component` | `unknown?` | Función componente opcional a renderizar. |
| `element` | `unknown?` | Elemento JSX opcional a renderizar. |
| `params` | `unknown?` | Parámetros dinámicos extraídos de la URL. |



<!-- @include: ../../../.fragments/modules/web/types/routeprops.md -->
## LinkProps

Propiedades aceptadas por [`Link`](./link.md):

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `to` | `string` | Ruta de destino de la navegación. |
| `class` | `string?` | Nombre opcional de clase CSS. |
| `className` | `string?` | Alias de `class`. |
| `target` | `string?` | Destino nativo del ancla. |
| `rel` | `string?` | Atributo nativo de relación. |
| `download` | `(string | bool)?` | Atributo nativo de descarga. |
| `id` | `string?` | Identificador nativo del ancla. |
| `title` | `string?` | Título nativo del ancla. |
| `aria-label` | `string?` | Nombre accesible del ancla. |
| `onClick` | `unknown?` | Manejador opcional de evento de clic. |



<!-- @include: ../../../.fragments/modules/web/types/linkprops.md -->
## NavLinkProps

Propiedades aceptadas por [`NavLink`](./link.md):

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `to` | `string` | Ruta de destino de la navegación. |
| `class` | `string?` | Nombre de clase CSS base. |
| `className` | `string?` | Alias de `class`. |
| `activeClass` | `string?` | Clase CSS aplicada al estar activo (por defecto: `"active"`). |
| `exact` | `bool?` | Exige una coincidencia exacta de la ruta. |
| `target` | `string?` | Destino nativo del ancla. |
| `rel` | `string?` | Atributo nativo de relación. |
| `download` | `(string | bool)?` | Atributo nativo de descarga. |
| `id` | `string?` | Identificador nativo del ancla. |
| `title` | `string?` | Título nativo del ancla. |
| `aria-label` | `string?` | Nombre accesible del ancla. |
| `aria-current` | `string?` | Valor del estado activo; por defecto: `"page"`. |
| `onClick` | `unknown?` | Manejador opcional de evento de clic. |



<!-- @include: ../../../.fragments/modules/web/types/navlinkprops.md -->
## EventTarget

Objeto de destino que entrega datos de entrada en eventos de formulario:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `value` | `string` | Valor de texto o numérico actual ingresado en el elemento objetivo. |
| `checked` | `boolean?` | Estado de selección para casillas de verificación y botones de radio. |
| `name` | `string?` | Atributo de nombre del control de formulario. |



<!-- @include: ../../../.fragments/modules/web/types/eventtarget.md -->
## FormEvent

Evento sintético de formulario entregado a los manejadores `onInput`, `onChange` y otros eventos del DOM:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `target` | `EventTarget` | El elemento del DOM que recibió la interacción del usuario. |
| `preventDefault` | `(() => void)?` | Cancela la acción predeterminada del navegador cuando se invoca. |
| `stopPropagation` | `(() => void)?` | Impide la propagación del evento en el árbol del DOM. |



<!-- @include: ../../../.fragments/modules/web/types/formevent.md -->
## MouseEvent

Evento sintético de mouse entregado a los manejadores `onClick`, `onMouseDown` y otros eventos del ratón:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `target` | `EventTarget` | El elemento del DOM que recibió el evento del ratón. |
| `clientX` | `i32` | Coordenada horizontal dentro de la ventana gráfica del cliente. |
| `clientY` | `i32` | Coordenada vertical dentro de la ventana gráfica del cliente. |
| `preventDefault` | `(() => void)?` | Cancela la acción predeterminada del navegador cuando se invoca. |
| `stopPropagation` | `(() => void)?` | Impide la propagación del evento en el árbol del DOM. |



<!-- @include: ../../../.fragments/modules/web/types/mouseevent.md -->
## KeyboardEvent

Evento sintético de teclado entregado a los manejadores `onKeyDown`, `onKeyUp` y `onKeyPress`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `target` | `EventTarget` | El elemento del DOM con foco durante la pulsación. |
| `key` | `string` | Valor de la tecla pulsada (ej: `"Enter"`, `"Escape"`). |
| `code` | `string` | Identificador físico del código de la tecla. |
| `preventDefault` | `(() => void)?` | Cancela la acción predeterminada del navegador cuando se invoca. |
| `stopPropagation` | `(() => void)?` | Impide la propagación del evento en el árbol del DOM. |




<!-- @include: ../../../.fragments/modules/web/types/keyboardevent.md -->
## DragEvent

Datos simplificados de arrastre expuestos por los handlers de eventos web de Tyrus:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `clientX` | `i32` | Coordenada horizontal del puntero en el área visible. |
| `clientY` | `i32` | Coordenada vertical del puntero en el área visible. |



<!-- @include: ../../../.fragments/modules/web/types/dragevent.md -->
## TouchEvent

Datos simplificados de toque expuestos por los handlers de eventos web de Tyrus:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `touchesCount` | `i32` | Cantidad de puntos de contacto activos. |



<!-- @include: ../../../.fragments/modules/web/types/touchevent.md -->
## FocusEvent

Datos simplificados de foco expuestos por los handlers de eventos web de Tyrus:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `isFocused` | `boolean` | Indica si el destino tiene el foco. |



<!-- @include: ../../../.fragments/modules/web/types/focusevent.md -->
## ShowProps

Propiedades aceptadas por el componente de renderizado condicional `<Show>`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `when` | `boolean` | Condición booleana que controla si se renderizan los hijos. |
| `fallback` | `unknown?` | Nodo o componente opcional renderizado cuando `when` resulta falso. |



<!-- @include: ../../../.fragments/modules/web/types/show.md -->
## For

Propiedades aceptadas por el componente de renderizado de listas reactivas `<For>`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `each` | `unknown` | Una matriz o descriptor reactivo que devuelve una colección de elementos. |
| `fallback` | `unknown?` | Nodo o componente opcional renderizado cuando la colección está vacía. |
| `keyBy` | `string?` | Propiedad propia del elemento que contiene una clave única de texto o numérica finita. |

Cuando se omite `keyBy`, `<For>` usa la posición del elemento como clave. Indica `keyBy` para listas de objetos que puedan reordenarse o filtrarse. Las claves deben ser únicas y estar presentes en cada elemento; las claves no válidas o duplicadas se informan en la consola y se conserva la lista renderizada anterior. Los slots reutilizados se mueven con sus claves. Cuando la raíz de una fila keyed es el mismo componente de función y su lista de hijos no cambia, reordenar o reemplazar el elemento actualiza las propiedades, incluido `index`, y conserva el owner, las señales locales y los nodos DOM. Otras formas de raíz se vuelven a renderizar y se descarta el ámbito anterior; la reconciliación recursiva de VNodes para todas las formas sigue pendiente.



<!-- @include: ../../../.fragments/modules/web/types/for.md -->
## SwitchProps

Propiedades aceptadas por el componente de flujo condicional exclusivo `<Switch>`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `fallback` | `unknown?` | Nodo o componente opcional renderizado cuando ninguna rama `<Match>` coincide. |



<!-- @include: ../../../.fragments/modules/web/types/switch.md -->
## MatchProps

Propiedades aceptadas por la rama condicional `<Match>` dentro de `<Switch>`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `when` | `boolean` | Condición booleana que controla si esta rama se renderiza. |



<!-- @include: ../../../.fragments/modules/web/types/match.md -->
## ErrorBoundaryProps

Propiedades aceptadas por el componente de contención de errores en tiempo de ejecución [`<ErrorBoundary>`](./error-boundary.md):

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `fallback` | `unknown?` | Nodo o callback de contingencia opcional `(err: WebError, reset: () => void) => VNode` renderizado cuando un subárbol falla. |



<!-- @include: ../../../.fragments/modules/web/types/errorboundary.md -->
## WebError

`WebError` representa un fallo del runtime del navegador, incluido el montaje en el DOM, el despacho de señales y las solicitudes HTTP JSON realizadas con `fetchJson` o `postJson`.

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `code` | `string` | Identificador estable del error (ej: `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Explicación legible del fallo. |

Los helpers de búsqueda JSON devuelven estos errores dentro de `Result`, no como rechazos de Promise. Los códigos estables de solicitud incluyen `ERR_WEB_FETCH_REQUEST`, `ERR_WEB_FETCH_HTTP`, `ERR_WEB_FETCH_ABORTED`, `ERR_WEB_FETCH_JSON`, `ERR_WEB_POST_REQUEST`, `ERR_WEB_POST_HTTP`, `ERR_WEB_POST_ABORTED`, `ERR_WEB_POST_SERIALIZE` y `ERR_WEB_POST_JSON`.



<!-- @include: ../../../.fragments/modules/web/types/weberror.md -->
## SuspenseProps

Propiedades aceptadas por el componente de coordinación asíncrona [`<Suspense>`](./suspense.md):

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `fallback` | `unknown?` | Nodo o componente de contingencia opcional renderizado mientras haya recursos hijos pendientes. |



<!-- @include: ../../../.fragments/modules/web/types/suspense.md -->
## Resource

`Resource<T>` representa un recurso reactivo asíncrono gestionado por `resource()`. Su descriptor invocable expone las propiedades reactivas `loading`, `error` y `status`; `status` puede ser `"pending"`, `"success"` o `"error"` según se resuelva la Promise. Una `Promise<Result<T, E>>` resuelta tiene estado `"success"` incluso cuando su valor es `Err`; inspecciona ese `Result` por separado. Durante una nueva carga, los datos anteriores siguen disponibles mientras el estado es `"pending"`; tras un rechazo, permanecen disponibles con estado `"error"` y el último error. Su fetcher recibe un valor opaco `unknown` que puede pasarse como señal de cancelación. `refetch` cancela la solicitud anterior cuando es posible. Al llamar a `mutate(value)`, se cancela la solicitud activa, se almacena `value`, se borra el error, `loading` pasa a `false` y `status` a `"success"`; se ignoran los resultados de la solicitud cancelada. Después de descartar el ámbito propietario, `mutate` no hace nada.

| Miembro | Tipo | Descripción |
|---------|------|-------------|
| `()` | `() => T` | Lee reactivamente el valor más reciente del recurso. |
| `loading` | `boolean` | Indica si la solicitud actual está pendiente. |
| `error` | `unknown?` | El error de la solicitud rechazada más reciente, si existe. |
| `status` | `string` | `"pending"`, `"success"` o `"error"` para la solicitud actual. |
| `refetch` | `() => void` | Inicia una solicitud nueva y cancela la anterior cuando es posible. |
| `mutate` | `(value: T) => void` | Confirma un valor local como dato correcto y cancela la solicitud activa cuando es posible. |

Las solicitudes simultáneas siguen la semántica de prevalencia de la solicitud más reciente, y se ignoran los resultados que se completan después de descartar el ámbito reactivo propietario. Al descartar el owner se envía una señal de cancelación cuando `AbortController` está disponible; un fetcher o una operación de red que ignore la señal puede continuar, pero su resultado no puede actualizar el recurso descartado.



<!-- @include: ../../../.fragments/modules/web/types/resource.md -->
## PortalProps

Propiedades aceptadas por el componente de superposición [`<Portal>`](./portal.md):

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `mount` | `unknown?` | Elemento DOM de destino o selector CSS donde se montarán los elementos secundarios (predeterminado: `document.body`). |



<!-- @include: ../../../.fragments/modules/web/types/portal.md -->
## DynamicProps

Propiedades aceptadas por el componente de renderizado dinamico [`<Dynamic>`](./dynamic.md):

| Campo | Tipo | Descripcion |
|-------|------|-------------|
| `component` | `unknown` | Funcion de componente, nombre de etiqueta en string o senal reactiva que determina el elemento a renderizar. |



<!-- @include: ../../../.fragments/modules/web/types/dynamic.md -->
## GeoPosition

Representa las coordenadas de posición geográfica y precisión del dispositivo cliente devueltas por `getCurrentPosition`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `latitude` | `f64` | Coordenada de latitud en grados decimales. |
| `longitude` | `f64` | Coordenada de longitud en grados decimales. |
| `accuracy` | `f64` | Nivel de precisión de las coordenadas medido en metros. |



<!-- @include: ../../../.fragments/modules/web/types/geoposition.md -->
## BatteryInfo

Representa la telemetría de batería del dispositivo y el estado de carga devueltos por `getBattery`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `level` | `f64` | Nivel actual de batería entre `0.0` (vacía) y `1.0` (llena). |
| `charging` | `boolean` | True si la batería del dispositivo está cargándose actualmente. |
| `chargingTime` | `f64` | Tiempo estimado restante hasta la carga completa en segundos. |



<!-- @include: ../../../.fragments/modules/web/types/batteryinfo.md -->
## ScreenInfo

Representa las dimensiones físicas y propiedades de la pantalla devueltas por `getScreenInfo`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `width` | `i32` | Ancho total de la pantalla en píxeles. |
| `height` | `i32` | Altura total de la pantalla en píxeles. |
| `availWidth` | `i32` | Ancho disponible de la pantalla excluyendo barras del sistema. |
| `availHeight` | `i32` | Altura disponible de la pantalla excluyendo barras del sistema. |
| `colorDepth` | `i32` | Profundidad de color en bits de la pantalla. |



<!-- @include: ../../../.fragments/modules/web/types/screeninfo.md -->
## NetworkInfo

Representa la telemetría de conectividad y red devuelta por `getNetworkInfo`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `effectiveType` | `string` | Tipo de red efectivo (ej. `"4g"`, `"3g"`). |
| `downlink` | `f64` | Ancho de banda de descarga estimado en megabits por segundo. |
| `rtt` | `i32` | Tiempo de latencia de ida y vuelta estimado en milisegundos. |
| `saveData` | `boolean` | Verdadero si el usuario activó el modo de ahorro de datos. |



<!-- @include: ../../../.fragments/modules/web/types/networkinfo.md -->
## StorageEstimate

Representa métricas de cuota y uso de almacenamiento local devueltas por `getStorageEstimate`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `quota` | `f64` | Cuota total de almacenamiento asignada a este sitio en bytes. |
| `usage` | `f64` | Espacio consumido actualmente por bases de datos y cachés locales en bytes. |



<!-- @include: ../../../.fragments/modules/web/types/storageestimate.md -->
## DomRect

Representa coordenadas y dimensiones rectangulares de un elemento devueltas por `getElementRect`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `x` | `f64` | Posición horizontal del origen del elemento respecto a la ventana gráfica. |
| `y` | `f64` | Posición vertical del origen del elemento respecto a la ventana gráfica. |
| `width` | `f64` | Ancho total del elemento en píxeles. |
| `height` | `f64` | Alto total del elemento en píxeles. |
| `top` | `f64` | Borde superior respecto a la ventana gráfica. |
| `right` | `f64` | Borde derecho respecto a la ventana gráfica. |
| `bottom` | `f64` | Borde inferior respecto a la ventana gráfica. |
| `left` | `f64` | Borde izquierdo respecto a la ventana gráfica. |



<!-- @include: ../../../.fragments/modules/web/types/domrect.md -->
## VirtualForProps

Propiedades aceptadas por el componente de virtualización de listas con altura fija `<VirtualFor>`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `each` | `unknown` | Un array o accessor reactivo que devuelve la colección. |
| `itemHeight` | `i32` | Altura fija y positiva de la fila en píxeles. |
| `height` | `i32` | Altura positiva del área de desplazamiento en píxeles. |
| `keyBy` | `string` | Propiedad propia del elemento con clave única de cadena o número finito. |
| `overscan` | `i32?` | Entero de 0 a 1000; filas adicionales renderizadas antes y después del área visible, valor predeterminado 3. |
| `fallback` | `unknown?` | Contenido opcional para una colección vacía. |
| `className` | `string?` | Clase aplicada al contenedor de desplazamiento. |
| `aria-label` | `string?` | Etiqueta accesible aplicada al contenedor de desplazamiento. |

El callback de renderizado recibe `(item, originalIndex)`. Las filas deben conservar la altura declarada; este componente no mide filas de altura variable.



<!-- @include: ../../.fragments/modules/web/types/virtualforprops.md -->

## VirtualWindow

Representa métricas de porción de virtualización calculadas devueltas por `calculateVirtualWindow`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `startIndex` | `i32` | Índice base cero del primer elemento a renderizar en la ventana virtual. |
| `endIndex` | `i32` | Índice límite superior exclusivo de elementos a renderizar en la ventana virtual. |
| `offsetY` | `i32` | Desplazamiento vertical superior en píxeles para posicionar espaciador. |
| `totalHeight` | `i32` | Altura total calculada en píxeles combinando todos los elementos. |



<!-- @include: ../../../.fragments/modules/web/types/virtualwindow.md -->
