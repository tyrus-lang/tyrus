---
title: Página, Historial y Desplazamiento
description: Cambie el título y los metadatos, recorra el historial, lea la URL y siga el tamaño y el desplazamiento de la ventana en tyrus:web.
---

# Página, Historial y Desplazamiento

Estas funciones actúan sobre la página en su conjunto: su título y metadatos, el historial del navegador, la URL, la visibilidad de la pestaña y el tamaño y la posición de desplazamiento de la ventana.

## Funciones

| Función | Firma | Descripción |
|---------|-------|-------------|
| `setTitle` | `(title: string) => void` | Actualiza el título del documento en el navegador (`document.title`). |
| `setMeta` | `(name: string, content: string) => void` | Establece o actualiza una etiqueta `<meta>` en el `<head>` del documento. |
| `setDocumentFavicon` | `(url: string) => void` | Actualiza o crea el enlace del icono (favicon) en el encabezado de la pagina. |
| `createDynamicFavicon` | `(emojiOrUrl: string) => void` | Actualiza dinamicamente el favicon del documento con URL de imagen o emoji renderizado en canvas. |
| `historyBack` | `() => void` | Retrocede un paso en el historial de navegación de la sesión. |
| `historyForward` | `() => void` | Avanza un paso en el historial de navegación de la sesión. |
| `historyGo` | `(delta: i32) => void` | Se desplaza pasos relativos en el historial de navegación. |
| `createHistoryState` | `(key: string, value: string) => void` | Actualiza o almacena par clave-valor directamente en el estado del historial. |
| `reloadPage` | `() => void` | Recarga la página actual en el navegador. |
| `printPage` | `() => void` | Abre el cuadro de diálogo de impresión nativo del navegador. |
| `getReferrer` | `() => string` | Devuelve la URL del documento de referencia que enlazo a la pagina actual. |
| `getSearchParam` | `(name: string) => string?` | Lee un parametro de query en la URL actual. |
| `setSearchParam` | `(name: string, value: string) => void` | Actualiza un parametro en la URL sin recargar la pagina. |
| `getHash` | `() => string` | Devuelve el fragmento hash actual de la URL. |
| `setHash` | `(hash: string) => void` | Actualiza el fragmento hash de la URL. |
| `matchRoute` | `(pattern: string, path: string) => string?` | Compara un patrón de ruta con una ruta y devuelve los parámetros como JSON; los escapes de porcentaje mal formados no coinciden. |
| `isDocumentVisible` | `() => boolean` | Devuelve verdadero si el documento de la página está visible. |
| `isDocumentFocused` | `() => boolean` | Devuelve verdadero si el documento tiene el foco activo. |
| `onVisibilityChange` | `(callback: (visible: boolean) => void) => () => void` | Escucha cambios en el estado de visibilidad del documento. |
| `createPageVisibilityTracker` | `(onVisible: () => void, onHidden: () => void) => () => void` | Rastrea visibilidad de pagina ejecutando callbacks cuando la pestana pasa a visible u oculta. |
| `createPageLeave` | `(onLeave: () => void) => () => void` | Activa callback cuando el cursor sale por el limite superior del documento. |
| `createBeforeUnloadPrompt` | `(message: string, isDirty: () => boolean) => () => void` | Intercepta beforeunload de la ventana solicitando confirmacion si existen cambios no guardados. |
| `isPrerender` | `() => boolean` | Comprueba si el documento se esta ejecutando en modo de prerenderizado. |
| `prefersColorScheme` | `() => string` | Devuelve `"dark"` o `"light"` según la preferencia de tema del sistema operativo. |
| `prefersReducedMotion` | `() => boolean` | Devuelve true si el usuario ha solicitado reducción de efectos de movimiento. |
| `createMediaQueryList` | `(query: string, onChange: (matches: boolean) => void) => () => void` | Escucha cambios de coincidencia de media queries CSS con disparo inicial y descarte de eventos. |
| `windowSize` | `() => [() => i32, () => i32]` | Devuelve lectores reactivos para innerWidth e innerHeight de la ventana. |
| `windowScroll` | `() => [() => i32, () => i32]` | Devuelve lectores reactivos para scrollX y scrollY de la ventana. |
| `windowWidth` | `() => i32` | Devuelve el ancho interno de la ventana del navegador en píxeles. |
| `windowHeight` | `() => i32` | Devuelve la altura interna de la ventana del navegador en píxeles. |
| `windowScrollX` | `() => i32` | Devuelve la coordenada horizontal actual de desplazamiento de la ventana. |
| `windowScrollY` | `() => i32` | Devuelve la coordenada vertical actual de desplazamiento de la ventana. |
| `getVisualViewportHeight` | `() => f64` | Devuelve altura exacta del visual viewport compensando teclado virtual en moviles. |
| `isVirtualKeyboardOpen` | `() => boolean` | Detecta si el teclado virtual en pantalla esta visible actualmente. |
| `scrollTo` | `(x: i32, y: i32) => void` | Desplaza la ventana a un conjunto específico de coordenadas. |
| `scrollBy` | `(x: i32, y: i32) => void` | Desplaza el documento en la ventana la cantidad especificada. |
| `scrollIntoView` | `(selector: string, smooth?: boolean) => void` | Desplaza el elemento coincidente al area visible. |
| `scrollIntoViewSmooth` | `(selector: string, block?: string) => void` | Desplaza viewport suavemente para alinear elemento destino al inicio, centro o base. |
| `scrollToElement` | `(selector: string, behavior?: string) => void` | Desplaza la ventana grafica para enfocar el elemento coincidente. |
| `scrollToTop` | `() => void` | Desplaza suavemente la ventana hasta la parte superior absoluta (scrollY: 0). |
| `scrollToBottom` | `() => void` | Desplaza suavemente la ventana hasta el final del cuerpo del documento. |
| `createSmoothScrollTop` | `(smooth?: boolean) => void` | Desplaza ventana o documento principal suave o instantaneamente hacia la parte superior. |
| `createSmoothScrollBottom` | `(smooth?: boolean) => void` | Desplaza ventana o documento principal suave o instantaneamente hacia la parte inferior. |
| `createScrollToOffset` | `(selector: string, top: i32, left?: i32, smooth?: boolean) => void` | Desplaza contenedor o documento a coordenadas de pixel exactas con animacion suave opcional. |
| `lockScroll` | `() => void` | Bloquea desplazamiento del cuerpo del documento compensando el ancho de la barra. |
| `unlockScroll` | `() => void` | Restaura el desplazamiento del cuerpo del documento y el espaciado original. |
| `getScrollbarWidth` | `() => f64` | Mide anchura de la barra de desplazamiento del sistema en pixeles via elemento invisible. |
| `createScrollProgress` | `(onProgress: (percent: f64) => void, selector?: string) => () => void` | Calcula continuamente el porcentaje de desplazamiento para barras de lectura. |
| `createScrollSpy` | `(headingsSelector: string, onActive: (activeId: string) => void) => () => void` | Rastrea desplazamiento de pagina resaltando el identificador de seccion de navegacion activa. |
| `createInfiniteScroll` | `(selector: string, onLoadMore: () => void, distance?: i32) => () => void` | Observa el desplazamiento del contenedor para activar paginacion automatica. |

## Dimensiones Reactivas de la Ventana

`windowSize()` y `windowScroll()` devuelven pares de getters reactivos `i32`. Se suscriben solo cuando se llaman dentro de un componente activo o de un owner creado con `createRoot`. Todos los llamadores activos comparten un listener `resize` y un listener `scroll`, sin importar cuántos getters u owners haya; descartar un owner elimina solo sus suscripciones, y el listener del navegador se elimina al descartar al último suscriptor. Las llamadas fuera de un owner devuelven la lectura actual sin instalar listeners globales. Las medidas fraccionarias del navegador se truncan para ajustarse a la API `i32`.

```tyrus
import { windowScroll, windowSize } from "tyrus:web";

const ViewportInfo = () => {
    const [width, height] = windowSize();
    const [scrollX, scrollY] = windowScroll();

    return (
        <p>Viewport: {width()} x {height()}, scroll: {scrollX()}, {scrollY()}</p>
    );
};
```
