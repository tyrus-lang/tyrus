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
| [`VNode`](./types/vnode.md) | Tipo opaco de nodo JSX; el tipo de retorno de los componentes se infiere. |
| [`Signal`](./types/signal.md) | Tipo genérico del valor reactivo devuelto por `signal`. |
| [`RouteProps`](./types/routeprops.md) | Patrón de ruta, vista renderizada y parámetros de ruta. |
| [`LocationInfo`](./types/locationinfo.md) | Ruta, query y fragmento actuales devueltos por `location`. |
| [`LinkProps`](./types/linkprops.md) | Destino y comportamiento de clic de `Link`. |
| [`NavLinkProps`](./types/navlinkprops.md) | Destino y clase activa de `NavLink`. |
| [`EventTarget`](./types/eventtarget.md) | Un elemento de la página, tal como lo entregan los eventos y `queryElement`. |
| [`FormEvent`](./types/formevent.md) | Destino y métodos de control de eventos de formulario. |
| [`MouseEvent`](./types/mouseevent.md) | Coordenadas y métodos de control de eventos del ratón. |
| [`PointerEvent`](./types/pointerevent.md) | Un evento del ratón que también dice de qué puntero proviene. |
| [`KeyboardEvent`](./types/keyboardevent.md) | Identidad de tecla y métodos de control de eventos de teclado. |
| [`DragEvent`](./types/dragevent.md) | Coordenadas del puntero, datos transferidos y métodos de control del arrastre. |
| [`DataTransfer`](./types/datatransfer.md) | Datos que transporta una operación de arrastre. |
| [`WebFile`](./types/webfile.md) | Un archivo que el visitante eligió o soltó en la página. |
| [`WebDate`](./types/webdate.md) | Un momento en la zona horaria del visitante. |
| [`TouchEvent`](./types/touchevent.md) | Cantidad de puntos de contacto activos. |
| [`FocusEvent`](./types/focusevent.md) | Si el destino tiene el foco, y de dónde vino o adónde fue. |
| [`ShowProps`](./types/showprops.md) | Condición y contenido alternativo de `<Show>`. |
| [`ForProps`](./types/forprops.md) | Elementos y contenido alternativo de `<For>`. |
| [`SwitchProps`](./types/switchprops.md) | Contenido alternativo de `<Switch>`. |
| [`MatchProps`](./types/matchprops.md) | Condición de una rama `<Match>`. |
| [`ErrorBoundaryProps`](./types/errorboundaryprops.md) | Interfaz alternativa o callback de recuperación de `<ErrorBoundary>`. |
| [`WebError`](./types/weberror.md) | Código estable y mensaje legible de fallos del runtime web. |
| [`SafeHtml`](./types/safehtml.md) | Valor opaco producido por `sanitizeHtml` o `escapeHtmlToSafeHtml` para el límite de `unsafeRawHtml`. |
| [`SuspenseProps`](./types/suspenseprops.md) | Contenido alternativo para recursos asíncronos pendientes. |
| [`Resource`](./types/resource.md) | Datos reactivos asíncronos con estado de carga y error. |
| [`TaskHandle`](./types/taskhandle.md) | Estado reactivo y controles de una tarea asíncrona. |
| [`PortalProps`](./types/portalprops.md) | Elemento o selector de destino para `<Portal>`. |
| [`DynamicProps`](./types/dynamicprops.md) | Componente o etiqueta seleccionados por `<Dynamic>`. |
| [`GeoPosition`](./types/geoposition.md) | Latitud, longitud y precisión de geolocalización. |
| [`BatteryInfo`](./types/batteryinfo.md) | Carga de batería e información sobre el tiempo de carga. |
| [`ScreenInfo`](./types/screeninfo.md) | Dimensiones de pantalla y profundidad de color. |
| [`NetworkInfo`](./types/networkinfo.md) | Tipo de conexión efectivo, ancho de banda, latencia y ahorro de datos. |
| [`StorageEstimate`](./types/storageestimate.md) | Cuota de almacenamiento del origen y uso actual. |
| [`DomRect`](./types/domrect.md) | Límites del elemento en relación con el área visible. |
| [`VirtualForProps`](./types/virtualforprops.md) | Ventana de altura fija, clave estable y opciones del contenedor de `<VirtualFor>`. |
| [`VirtualWindow`](./types/virtualwindow.md) | Rango de elementos visibles y desplazamientos de diseño de la virtualización. |

