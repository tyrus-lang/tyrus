---
title: Ciclo de Vida (onMount y onCleanup)
description: Registre devoluciones de llamada de ciclo de vida y manejadores de limpieza reactiva en tyrus:web.
---

# onMount & onCleanup

`tyrus:web` proporciona primitivas de ciclo de vida diseñadas para aplicaciones reactivas de granularidad fina: `onMount` se ejecuta una única vez después de que el componente se monta en el DOM, y `onCleanup` se ejecuta cuando una computación reactiva se vuelve a evaluar o cuando el componente se desmonta.

## onMount

`onMount` programa una devolución de llamada para ejecutarse una sola vez tras el montaje del componente en el navegador. Es ideal para inicializar contextos de Canvas/WebGL, configurar escuchadores de eventos globales o iniciar cargas asíncronas iniciales de datos.

### Firma

```tyrus
function onMount<T>(fn: () => T): void
```

La devolución de llamada puede ser síncrona o asíncrona (`async () => Promise<void>`). Si devuelve una función de limpieza, esta se registra automáticamente para ejecutarse al desmontar.

### Ejemplo

```tyrus
import { onMount, signal } from "tyrus:web";

export const Clock = () => {
    let [time, setTime] = signal<string>("Loading...");

    onMount(() => {
        const update = () => {
            setTime(new Date().toLocaleTimeString());
        };
        update();
        const intervalId = setInterval(update, 1000);

        // Returning a cleanup function automatically registers it
        return () => {
            clearInterval(intervalId);
        };
    });

    return (
        <div class="clock-card">
            <span>Current time: {time}</span>
        </div>
    );
};
```

Los temporizadores creados mientras hay un ámbito reactivo activo se cancelan automáticamente al descartar ese ámbito. Esto incluye los temporizadores creados dentro de `onMount` y `effect`; llamar a `clearInterval` o `clearTimeout` antes también quita el temporizador de la lista de limpieza del ámbito, y un timeout libera su propiedad en cuanto se ejecuta.

Los handlers DOM declarados con propiedades como `onClick` y `onInput` se ejecutan con el owner, el límite de errores y el contexto de Suspense capturados al renderizar el elemento. Los listeners, incluidos `bind:value` y `bind:checked`, se eliminan al descartar el owner. Se ignora cualquier evento pendiente de un owner ya descartado. Así, los recursos creados sincrónicamente por un handler, como `deviceOrientation`, siguen el ciclo de vida del componente sin limpieza manual.

```tyrus
import { deviceOrientation, getDeviceHeading, signal } from "tyrus:web";

const Compass = () => {
    const [heading, setHeading] = signal<f64>(getDeviceHeading());

    return (
        <button onClick={() => deviceOrientation((alpha) => setHeading(alpha))}>
            Start compass: {heading()}
        </button>
    );
};
```

Los descartadores devueltos por `broadcastSubscribe`, `createIntersectionObserver`, `createResizeObserver`, `createMutationObserver`, `onShortcut`, `deviceOrientation`, `deviceMotion`, `onVisibilityChange`, `onOnlineChange`, `onClickOutside`, `onHover` y `createInfiniteScroll` se registran en el ámbito activo. Cada descartador es idempotente y puede llamarse antes de descartar el ámbito; las llamadas realizadas sin un ámbito activo deben ser descartadas explícitamente por quien las llama.

`onOnlineChange` comparte un listener `online` y otro `offline` entre las suscripciones activas. Sus callbacks se ejecutan con el owner, el límite de errores y el contexto de Suspense capturados al suscribirse, por lo que los recursos creados por el callback se descartan con ese owner. Si se llama sin un owner activo, devuelve un disposer manual y mantiene la suscripción hasta que se invoque.

```tyrus
import { isOnline, onOnlineChange, signal } from "tyrus:web";

const NetworkStatus = () => {
    const [online, setOnline] = signal<boolean>(isOnline());
    onOnlineChange((nextOnline: boolean): void => {
        setOnline(nextOnline);
    });

    return <p>Network: {online() ? "Online" : "Offline"}</p>;
};
```

`createWebSocket` y `createWebSocketClient` cierran sus conexiones cuando se descarta el ámbito activo; sus emisores no hacen nada y se ignoran los callbacks tardíos. `createWorker` y `createSharedWorker` terminan el worker o cierran sus puertos, desactivan los emisores e ignoran los mensajes tardíos. `createWorkerPool` termina todos los workers, incluidos los ocupados, y resuelve las tareas en cola y activas con `Err(WebError)` al descartar su ámbito. `runWorkerTask` termina su worker y resuelve su promesa pendiente con `Err(WebError)` al descartar el ámbito; `createWorkerTaskQueue` resuelve las tareas en cola y activas con `Err(WebError)` y detiene los nuevos despachos. Las tareas de worker usan los códigos estables `ERR_WEB_WORKER_UNSUPPORTED`, `ERR_WEB_WORKER_CREATE_FAILED`, `ERR_WEB_WORKER_TASK_FAILED`, `ERR_WEB_WORKER_RESULT_SERIALIZE`, `ERR_WEB_WORKER_POOL_UNAVAILABLE` y `ERR_WEB_WORKER_DISPOSED`. `createBroadcastChannel` cierra el canal, desactiva el emisor e ignora los mensajes posteriores. Sin un ámbito activo, quien llama debe terminar estos recursos.

Cada componente funcional renderizado por `tyrus:web` se ejecuta bajo un ámbito hijo. Los effects, recursos y callbacks de `onCleanup` creados durante la llamada del componente pertenecen a ese ámbito. Cuando una rama reactiva como `Show` reemplaza el componente, su ámbito y sus effects anidados se descartan antes de renderizar el reemplazo.

`Show` y `Switch` descartan la rama activa cada vez que cambia su condición y crean un ámbito nuevo para la rama seleccionada. Al volver a seleccionar una rama ya mostrada, se crean nuevas instancias de componentes y se ejecutan de nuevo sus callbacks de montaje.

`requestAnimationFrame`, `requestIdleCallback`, `createEventSource`, `animateElement`, `createSpatialAudio` y `createA11yAnnouncer` también vinculan sus recursos del navegador al ámbito activo. Los callbacks de frame ejecutados liberan sus registros de limpieza; el descarte cancela callbacks pendientes, cierra flujos de eventos y contextos de audio, cancela animaciones y desactiva los anuncios. La región de accesibilidad compartida solo se elimina si la creó Tyrus y se descarta su último announcer propietario.

Los mensajes de `createWebSocket`, `createWebSocketClient`, `createEventSource`, `createWorker`, `createSharedWorker`, `createBroadcastChannel`, `broadcastSubscribe` y los callbacks de observadores se ejecutan con el ámbito, el límite de errores y el contexto de suspense que crearon el recurso. Los ámbitos descartados ignoran mensajes posteriores, y las limpiezas registradas por un callback de mensaje pertenecen a ese ámbito.

## onCleanup

`onCleanup` registra una devolución de llamada de descarte que se ejecuta cuando el ámbito reactivo circundante (como un `effect`) se vuelve a ejecutar o cuando el componente se desmonta.

### Firma

```tyrus
function onCleanup(fn: () => void): void
```

### Ejemplo

```tyrus
import { effect, onCleanup, signal } from "tyrus:web";

export const WindowTracker = () => {
    let [width, setWidth] = signal<i32>(0);

    effect(() => {
        const handleResize = () => {
            setWidth(window.innerWidth as i32);
        };
        window.addEventListener("resize", handleResize);

        onCleanup(() => {
            window.removeEventListener("resize", handleResize);
        });
    });

    return (
        <p>Window width: {width}px</p>
    );
};
```

## Temporizadores y Utilidades

### Dimensiones Reactivas de la Ventana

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

El módulo `tyrus:web` exporta temporizadores del navegador y utilidades de página directamente:

Los utilitarios de metadatos devuelven valores de las API disponibles en el navegador. Cuando una API no existe, dimensiones de pantalla, memoria, núcleos de CPU y métricas de red desconocidos usan cero; el tipo de red usa `unknown`; user agent e idioma usan una cadena vacía; y la lista de idiomas usa una lista vacía. Conectividad, visibilidad y foco del documento devuelven `false`. `isLowPowerMode` usa actualmente la preferencia de movimiento reducido como indicación y no detecta batería ni el modo de energía del sistema operativo. `isWasmSupported` consulta el soporte de WebAssembly del runtime JavaScript.

| Función | Firma | Descripción |
|---------|-------|-------------|
| `setInterval` | `(fn: () => void, ms: i32) => i32` | Ejecuta repetidamente una función con un retraso de tiempo fijo entre cada llamada. |
| `clearInterval` | `(id: i32) => void` | Cancela una acción temporizada establecida previamente por `setInterval`. |
| `setTimeout` | `(fn: () => void, ms: i32) => i32` | Establece un temporizador que ejecuta una función una vez tras expirar el tiempo. |
| `clearTimeout` | `(id: i32) => void` | Cancela un timeout establecido previamente por `setTimeout`. |
| `setTitle` | `(title: string) => void` | Actualiza el título del documento en el navegador (`document.title`). |
| `setMeta` | `(name: string, content: string) => void` | Establece o actualiza una etiqueta `<meta>` en el `<head>` del documento. |
| `getStorageItem` | `(key: string) => string?` | Lee una entrada de `localStorage` del navegador; devuelve ausencia cuando el acceso no está disponible o se deniega. |
| `setStorageItem` | `(key: string, value: string) => void` | Escribe una entrada en `localStorage` del navegador. |
| `removeStorageItem` | `(key: string) => void` | Elimina una entrada de `localStorage` del navegador. |
| `clearStorage` | `() => void` | Limpia todas las entradas de `localStorage` del navegador. |
| `getSessionItem` | `(key: string) => string?` | Lee una entrada de `sessionStorage` del navegador. |
| `setSessionItem` | `(key: string, value: string) => void` | Escribe una entrada en `sessionStorage` del navegador. |
| `removeSessionItem` | `(key: string) => void` | Elimina una entrada de `sessionStorage` del navegador. |
| `clearSession` | `() => void` | Limpia todas las entradas de `sessionStorage` del navegador. |
| `getCookie` | `(name: string) => string?` | Lee nombres y valores de cookie codificados por porcentaje desde `document.cookie`; los escapes de valor malformados devuelven ausencia. |
| `setCookie` | `(name: string, value: string) => void` | Escribe una cookie en `document.cookie`. |
| `removeCookie` | `(name: string) => void` | Elimina una cookie fijando su caducidad en el pasado. |
| `clipboardWriteText` | `(text: string) => Promise<Result<void, WebError>>` | Escribe texto de forma asíncrona en el portapapeles del sistema y devuelve errores estructurados del navegador. |
| `clipboardReadText` | `() => Promise<Result<string, WebError>>` | Lee texto de forma asíncrona desde el portapapeles del sistema y devuelve errores estructurados del navegador. |
| `requestAnimationFrame` | `(fn: () => void) => i32` | Encola una función de retorno antes del siguiente repintado del navegador. |
| `cancelAnimationFrame` | `(id: i32) => void` | Cancela una solicitud de fotograma de animación programada previamente. |
| `performanceNow` | `() => f64` | Devuelve una marca de tiempo de alta resolución en milisegundos. |
| `scrollTo` | `(x: i32, y: i32) => void` | Desplaza la ventana a un conjunto específico de coordenadas. |
| `scrollBy` | `(x: i32, y: i32) => void` | Desplaza el documento en la ventana la cantidad especificada. |
| `isOnline` | `() => boolean` | Devuelve true si el navegador tiene conectividad de red. |
| `vibrate` | `(durationMs: i32) => boolean` | Hace vibrar el dispositivo si el hardware lo soporta. |
| `prefersColorScheme` | `() => string` | Devuelve `"dark"` o `"light"` según la preferencia de tema del sistema operativo. |
| `prefersReducedMotion` | `() => boolean` | Devuelve true si el usuario ha solicitado reducción de efectos de movimiento. |
| `setCssVariable` | `(name: string, value: string) => void` | Establece el valor de una variable CSS personalizada en la raíz del documento. |
| `getCssVariable` | `(name: string) => string` | Lee el valor computado de una variable CSS personalizada. |
| `requestFullscreen` | `() => Promise<Result<void, WebError>>` | Solicita el modo de pantalla completa e informa de API no compatible, contexto inseguro, cancelación o fallos del navegador. |
| `exitFullscreen` | `() => Promise<Result<void, WebError>>` | Sale del modo de pantalla completa e informa de API no compatible o fallos del navegador. |
| `isFullscreen` | `() => boolean` | Devuelve true si el documento está actualmente en modo de pantalla completa. |
| `requestIdleCallback` | `(fn: () => void) => i32` | Pone en cola una tarea de baja prioridad durante periodos de inactividad del navegador. |
| `cancelIdleCallback` | `(id: i32) => void` | Cancela una tarea inactiva programada previamente. |
| `speak` | `(text: string) => void` | Sintetiza voz a partir de texto utilizando la Web Speech Synthesis API. |
| `cancelSpeech` | `() => void` | Cancela cualquier reproducción de síntesis de voz en curso. |
| `share` | `(title: string, text: string, url: string) => Promise<Result<void, WebError>>` | Abre el uso compartido nativo y devuelve errores estructurados de compatibilidad, contexto inseguro, cancelación, permiso o navegador. |
| `canShare` | `() => boolean` | Devuelve true si el dispositivo soporta compartir contenidos de forma nativa. |
| `requestNotificationPermission` | `() => Promise<Result<string, WebError>>` | Solicita permiso al usuario para mostrar notificaciones del sistema e informa de fallos del navegador con códigos estables. |
| `showNotification` | `(title: string, body: string) => void` | Muestra una notificación nativa del sistema operativo. |
| `setAppBadge` | `(count: i32) => Promise<Result<void, WebError>>` | Establece el indicador del icono de la aplicación o devuelve errores estructurados de compatibilidad, seguridad y navegador. |
| `clearAppBadge` | `() => Promise<Result<void, WebError>>` | Borra el indicador del icono de la aplicación o devuelve errores estructurados de compatibilidad, seguridad y navegador. |
| `windowWidth` | `() => i32` | Devuelve el ancho interno de la ventana del navegador en píxeles. |
| `windowHeight` | `() => i32` | Devuelve la altura interna de la ventana del navegador en píxeles. |
| `windowScrollX` | `() => i32` | Devuelve la coordenada horizontal actual de desplazamiento de la ventana. |
| `windowScrollY` | `() => i32` | Devuelve la coordenada vertical actual de desplazamiento de la ventana. |
| `getCurrentPosition` | `() => Promise<Result<GeoPosition, WebError>>` | Obtiene la posición geográfica actual o devuelve un error estructurado del navegador. |
| `getBattery` | `() => Promise<Result<BatteryInfo, WebError>>` | Devuelve el estado de la batería o un error estructurado de compatibilidad/lectura. |
| `requestWakeLock` | `() => Promise<Result<boolean, WebError>>` | Solicita un bloqueo de pantalla e informa de fallos de compatibilidad, contexto inseguro, permiso o cancelación. |
| `releaseWakeLock` | `() => Promise<Result<void, WebError>>` | Libera un bloqueo de pantalla activo e informa de errores de liberación. |
| `broadcastPost` | `(channel: string, message: string) => void` | Emite un mensaje a todas las pestañas en el canal indicado. |
| `broadcastSubscribe` | `(channel: string, handler: (message: string) => void) => () => void` | Se suscribe a mensajes en un canal de difusión con limpieza automática. |
| `registerServiceWorker` | `(scriptUrl: string) => Promise<Result<void, WebError>>` | Registra un Service Worker o devuelve un error estructurado del navegador; el funcionamiento sin conexión depende de la implementación del worker. |
| `unregisterServiceWorker` | `() => Promise<Result<boolean, WebError>>` | Elimina el registro del Service Worker e informa de fallos de consulta o eliminación. |
| `announce` | `(message: string) => void` | Inyecta un mensaje accesible en una región viva ARIA. |
| `createIntersectionObserver` | `(selector: string, callback: (isIntersecting: boolean) => void) => () => void` | Observa la visibilidad de un elemento en el viewport. |
| `createResizeObserver` | `(selector: string, callback: (width: i32, height: i32) => void) => () => void` | Observa los cambios dimensionales de un elemento en pantalla. |
| `getScreenInfo` | `() => ScreenInfo` | Devuelve las dimensiones físicas de la pantalla y la profundidad de color. |
| `getNetworkInfo` | `() => NetworkInfo` | Devuelve velocidad de conexión, tipo efectivo y métricas de red. |
| `getUserAgent` | `() => string` | Devuelve la identificación de user agent del navegador. |
| `getLanguage` | `() => string` | Devuelve el idioma preferido configurado en el navegador. |
| `isDocumentVisible` | `() => boolean` | Devuelve verdadero si el documento de la página está visible. |
| `isDocumentFocused` | `() => boolean` | Devuelve verdadero si el documento tiene el foco activo. |
| `historyBack` | `() => void` | Retrocede un paso en el historial de navegación de la sesión. |
| `historyForward` | `() => void` | Avanza un paso en el historial de navegación de la sesión. |
| `historyGo` | `(delta: i32) => void` | Se desplaza pasos relativos en el historial de navegación. |
| `reloadPage` | `() => void` | Recarga la página actual en el navegador. |
| `focus` | `(selector: string) => void` | Da foco al primer elemento que coincide con el selector CSS. |
| `blur` | `(selector: string) => void` | Quita el foco del primer elemento que coincide con el selector CSS. |
| `downloadFile` | `(filename: string, content: string, mimeType?: string) => void` | Inicia una descarga virtual de contenido generado en el cliente. |
| `printPage` | `() => void` | Abre el cuadro de diálogo de impresión nativo del navegador. |
| `beep` | `(freq?: f64, durationMs?: f64) => void` | Sintetiza un tono de audio utilizando la Web Audio API. |
| `onShortcut` | `(keyCombo: string, handler: () => void) => () => void` | Registra un atajo de teclado global con limpieza automática. |
| `idbSet` | `(key: string, value: string) => Promise<Result<boolean, WebError>>` | Almacena un par de cadenas en el almacén compartido `tyrus_storage_db/keyval` y devuelve errores estructurados si falla. |
| `idbGet` | `(key: string) => Promise<Result<string, WebError>>` | Recupera un valor del almacén compartido `tyrus_storage_db/keyval`; una clave ausente se resuelve como una cadena vacía. |
| `idbDelete` | `(key: string) => Promise<Result<boolean, WebError>>` | Elimina una entrada del almacén compartido `tyrus_storage_db/keyval` y devuelve errores estructurados si falla. |
| `idbClear` | `() => Promise<Result<boolean, WebError>>` | Limpia el almacén compartido `tyrus_storage_db/keyval` y devuelve errores estructurados si falla. |
| `watchPosition` | `(callback: (pos: GeoPosition) => void) => i32` | Monitorea continuamente la posicion geografica del dispositivo. |
| `clearWatch` | `(watchId: i32) => void` | Cancela el monitoreo de posicion geografica. |
| `createWebSocket` | `(url: string, onMessage: (msg: string) => void) => (data: string) => void` | Abre una conexion WebSocket y devuelve una funcion emisora de mensajes. |
| `createEventSource` | `(url: string, onMessage: (msg: string) => void) => () => void` | Establece conexion Server-Sent Events (SSE) y devuelve callback de cierre. |
| `createWorker` | `(scriptUrl: string, onMessage: (msg: string) => void) => (data: string) => void` | Crea un hilo dedicado de Web Worker y devuelve la funcion postMessage. |
| `createMutationObserver` | `(selector: string, callback: () => void) => () => void` | Observa mutaciones en el arbol DOM en el selector y devuelve limpieza. |
| `getUserMedia` | `(video: boolean, audio: boolean) => Promise<Result<boolean, WebError>>` | Solicita permiso para cámara y micrófono, detiene todas las pistas obtenidas y devuelve errores estructurados de compatibilidad, seguridad, permiso, cancelación y solicitud. |
| `getDisplayMedia` | `() => Promise<Result<boolean, WebError>>` | Solicita una superficie de pantalla, detiene todas las pistas obtenidas y devuelve errores estructurados de compatibilidad, seguridad, permiso, cancelación y solicitud. |
| `cachePut` | `(cacheName: string, url: string, content: string) => Promise<Result<boolean, WebError>>` | Guarda texto en Cache Storage y devuelve errores estructurados de compatibilidad, seguridad y escritura. |
| `cacheMatch` | `(cacheName: string, url: string) => Promise<Result<string, WebError>>` | Lee texto de Cache Storage; una entrada ausente se resuelve como cadena vacía y los fallos del navegador se estructuran. |
| `cacheDelete` | `(cacheName: string, url: string) => Promise<Result<boolean, WebError>>` | Elimina una entrada de Cache Storage; una entrada ausente se resuelve como `false` y los fallos del navegador se estructuran. |
| `createContext` | `<T>(defaultValue: T) => [() => T, (value: T) => void]` | Crea un getter y setter reactivos para un valor, respaldados por una señal. No proporciona proveedores ni consumidores vinculados al árbol de componentes. |
| `createStore` | `<T>(initialValue: T) => [T, (value: T) => void]` | Crea un proxy reactivo para un objeto o array. Se rastrean las lecturas anidadas y las mutaciones anidadas notifican a las computaciones activas; el setter aplica una actualización superficial. |
| `windowSize` | `() => [() => i32, () => i32]` | Devuelve lectores reactivos para innerWidth e innerHeight de la ventana. |
| `windowScroll` | `() => [() => i32, () => i32]` | Devuelve lectores reactivos para scrollX y scrollY de la ventana. |
| `inViewport` | `(selector: string) => () => boolean` | Devuelve una senal reactiva indicando si el elemento es visible en el viewport. |
| `scrollIntoView` | `(selector: string, smooth?: boolean) => void` | Desplaza el elemento coincidente al area visible. |
| `cryptoRandomUUID` | `() => string` | Genera un identificador UUID v4 criptograficamente seguro. |
| `queryPermission` | `(name: string) => Promise<Result<string, WebError>>` | Consulta un permiso del navegador y distingue el estado del permiso de las API no disponibles y los fallos de consulta. |
| `deviceOrientation` | `(callback: (alpha: f64, beta: f64, gamma: f64) => void) => () => void` | Escucha cambios en la orientacion del dispositivo con limpieza automatica. |
| `deviceMotion` | `(callback: (accelX: f64, accelY: f64, accelZ: f64) => void) => () => void` | Escucha telemetria de aceleracion del dispositivo. |
| `getSearchParam` | `(name: string) => string?` | Lee un parametro de query en la URL actual. |
| `setSearchParam` | `(name: string, value: string) => void` | Actualiza un parametro en la URL sin recargar la pagina. |
| `getHash` | `() => string` | Devuelve el fragmento hash actual de la URL. |
| `setHash` | `(hash: string) => void` | Actualiza el fragmento hash de la URL. |
| `measureText` | `(text: string, font: string) => f64` | Mide el ancho del texto en pixeles mediante canvas. |
| `createSignal` | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Alias canonico para creacion de senal reactiva. |
| `createEffect` | `(fn: () => void) => void` | Alias canonico para ejecucion de efecto reactivo. |
| `createMemo` | `<T>(fn: () => T) => Signal<T>` | Alias canonico para senal computada derivada. |
| `fetchText` | `(url: string, signal?: unknown) => Promise<Result<string, WebError>>` | Ejecuta solicitud HTTP GET y devuelve el texto o un error estructurado. |
| `putJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Ejecuta solicitud HTTP PUT con carga JSON. |
| `patchJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Ejecuta solicitud HTTP PATCH con carga JSON. |
| `deleteJson` | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Ejecuta solicitud HTTP DELETE y analiza la respuesta JSON. |
| `base64Encode` | `(raw: string) => string` | Codifica los bytes UTF-8 de una cadena en Base64; devuelve una cadena vacía si la codificación no está disponible o falla. |
| `base64Decode` | `(encoded: string) => string` | Decodifica bytes Base64 como UTF-8; devuelve una cadena vacía para entradas inválidas o APIs de decodificación no disponibles. |
| `encodeUri` | `(str: string) => string` | Codifica componente de URI reemplazando caracteres especiales. |
| `decodeUri` | `(str: string) => string` | Descodifica componente de URI al texto original. |
| `createBlobUrl` | `(content: string, mimeType?: string) => string` | Crea una URL de blob exclusiva representando el contenido indicado. |
| `revokeBlobUrl` | `(url: string) => void` | Libera una URL de blob existente creada en el navegador. |
| `onVisibilityChange` | `(callback: (visible: boolean) => void) => () => void` | Escucha cambios en el estado de visibilidad del documento. |
| `onOnlineChange` | `(callback: (online: boolean) => void) => () => void` | Escucha cambios de conectividad de red con descarte automatico. |
| `canvasToDataUrl` | `(selector: string, mimeType?: string) => string` | Exporta contenido del lienzo canvas como data URL base64. |
| `getSelectionText` | `() => string` | Devuelve el texto actualmente seleccionado en el documento. |
| `clearSelection` | `() => void` | Limpia la seleccion de texto activa en la ventana. |
| `resetForm` | `(selector: string) => void` | Restablece los campos del formulario que coincide con el selector. |
| `getHardwareConcurrency` | `() => i32` | Retorna el numero de nucleos logicos del procesador disponibles en el navegador. |
| `getDeviceMemory` | `() => f64` | Retorna la cantidad aproximada de memoria RAM en gigabytes. |
| `supportsCss` | `(property: string, value: string) => boolean` | Valida si el motor CSS soporta el par de propiedad y valor. |
| `getStorageEstimate` | `() => Promise<Result<StorageEstimate, WebError>>` | Consulta cuota y uso mediante StorageManager e informa APIs no compatibles, contextos inseguros y fallos de operación mediante `WebError`. |
| `isStoragePersisted` | `() => Promise<Result<boolean, WebError>>` | Verifica si el almacenamiento persistente fue concedido al sitio. |
| `requestStoragePersistence` | `() => Promise<Result<boolean, WebError>>` | Solicita persistencia permanente de datos frente a desalojo automatico. |
| `getElementRect` | `(selector: string) => DomRect` | Obtiene coordenadas geometricas y dimensiones del elemento via getBoundingClientRect. |
| `animateElement` | `(selector: string, keyframesJson: string, optionsJson?: string) => () => void` | Ejecuta animaciones aceleradas por hardware con funcion de cancelacion. |
| `getSpeechVoices` | `() => string[]` | Lista nombres de perfiles de voz soportados por la sintesis vocal del navegador. |
| `getScreenOrientation` | `() => string` | Retorna el tipo de orientacion de la pantalla (por ejemplo landscape-primary). |
| `lockScreenOrientation` | `(orientation: string) => Promise<Result<boolean, WebError>>` | Bloquea la orientación de pantalla o devuelve un error estructurado para APIs no compatibles, contextos inseguros, orientaciones no válidas o contextos de navegación no aptos. |
| `unlockScreenOrientation` | `() => void` | Libera bloqueos de orientacion de la pantalla. |
| `copyToClipboard` | `(text: string) => Promise<Result<boolean, WebError>>` | Escribe texto en el portapapeles mediante Async Clipboard API y devuelve un éxito o error estructurado. |
| `readFromClipboard` | `() => Promise<Result<string, WebError>>` | Lee texto del portapapeles mediante Async Clipboard API y devuelve un éxito o error estructurado. |
| `watch` | `<T>(accessor: () => T, callback: (current: T, prev: T) => void) => () => void` | Observa un computo reactivo y dispara un callback con valores anterior y actual. |
| `createPrevious` | `<T>(accessor: () => T) => () => T?` | Crea un descriptor de acceso reactivo que devuelve el valor anterior de una senal. |

Las operaciones de Storage Manager y el bloqueo de orientación distinguen APIs no compatibles, contextos inseguros y fallos del navegador mediante valores estables en `WebError.code`: `ERR_WEB_STORAGE_SECURE_CONTEXT`, `ERR_WEB_STORAGE_ESTIMATE_UNSUPPORTED`, `ERR_WEB_STORAGE_ESTIMATE_FAILED`, `ERR_WEB_STORAGE_PERSISTENCE_UNSUPPORTED`, `ERR_WEB_STORAGE_PERSISTENCE_STATUS_FAILED`, `ERR_WEB_STORAGE_PERSISTENCE_REQUEST_FAILED`, `ERR_WEB_ORIENTATION_SECURE_CONTEXT`, `ERR_WEB_ORIENTATION_UNSUPPORTED`, `ERR_WEB_ORIENTATION_NOT_ALLOWED`, `ERR_WEB_ORIENTATION_INVALID` y `ERR_WEB_ORIENTATION_LOCK_FAILED`. `requestStoragePersistence()` devuelve `Ok(false)` cuando el navegador rechaza la persistencia; el bloqueo de orientación debe ejecutarse en un contexto de navegación apto y puede requerir un gesto del usuario o pantalla completa. `createScreenOrientationLock` sigue el mismo contrato de resultado que `lockScreenOrientation`.
| `addClass` | `(selector: string, className: string) => void` | Agrega una clase CSS al elemento coincidente con el selector. |
| `removeClass` | `(selector: string, className: string) => void` | Elimina una clase CSS del elemento coincidente con el selector. |
| `toggleClass` | `(selector: string, className: string) => boolean` | Alterna una clase CSS en el elemento coincidente con el selector y devuelve su presencia. |
| `hasClass` | `(selector: string, className: string) => boolean` | Comprueba si el elemento coincidente con el selector contiene una clase determinada. |
| `getElementText` | `(selector: string) => string` | Devuelve el textContent del primer elemento coincidente con el selector. |
| `setElementText` | `(selector: string, text: string) => void` | Actualiza el textContent del primer elemento coincidente con el selector. |
| `getElementValue` | `(selector: string) => string` | Lee el valor actual de input o textarea del elemento coincidente con el selector. |
| `setElementValue` | `(selector: string, value: string) => void` | Actualiza el valor actual de input o textarea del elemento coincidente con el selector. |
| `getElementAttribute` | `(selector: string, name: string) => string?` | Lee el valor del atributo de un elemento coincidente con el selector. |
| `setElementAttribute` | `(selector: string, name: string, value: string) => void` | Establece el valor del atributo de un elemento coincidente con el selector. |
| `removeElementAttribute` | `(selector: string, name: string) => void` | Elimina el atributo de un elemento coincidente con el selector. |
| `hasElementAttribute` | `(selector: string, name: string) => boolean` | Comprueba si un elemento coincidente con el selector tiene el atributo especificado. |
| `getFormData` | `(selector: string) => string` | Devuelve las entradas como JSON, conserva los nombres repetidos como arrays y los archivos como objetos de metadatos. |
| `serializeForm` | `(selector: string) => string` | Serializa campos en una cadena de consulta y conserva los nombres repetidos. |
| `playTone` | `(freq: f64, durationMs: f64, typeName?: string) => void` | Sintetiza un tono de audio mediante el analizador Web Audio compartido y la salida de audio. |
| `performanceMark` | `(markName: string) => void` | Crea una marca temporal en la linea de tiempo de rendimiento del navegador. |
| `performanceMeasure` | `(measureName: string, startMark?: string, endMark?: string) => f64` | Mide la duracion transcurrida entre marcas de rendimiento en milisegundos. |
| `clearPerformanceMarks` | `(name?: string) => void` | Borra las marcas de rendimiento almacenadas de la memoria del navegador. |
| `clearPerformanceMeasures` | `(name?: string) => void` | Borra las medidas de rendimiento almacenadas de la memoria del navegador. |
| `calculateVirtualWindow` | `(totalItems: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32, overscan?: i32) => VirtualWindow` | Limita las entradas a enteros válidos, mantiene el rango visible dentro del número de elementos aunque scrollTop supere el contenido y limita las métricas en píxeles a i32::MAX. |
| `buildUrl` | `(base: string, paramsJson: string) => string` | Da formato a una cadena de URL con parametros de busqueda serializados. |
| `matchRoute` | `(pattern: string, path: string) => string?` | Compara un patrón de ruta con una ruta y devuelve los parámetros como JSON; los escapes de porcentaje mal formados no coinciden. |
| `setElementStyle` | `(selector: string, property: string, value: string) => void` | Modifica directamente la propiedad de estilo CSS en linea en el elemento. |
| `getElementStyle` | `(selector: string, property: string) => string` | Obtiene el valor computado de la propiedad de estilo CSS del elemento. |
| `insertHtml` | `(selector: string, position: string, html: string) => void` | Inserta marcado HTML adyacente al elemento coincidente con el selector. |
| `removeElement` | `(selector: string) => void` | Elimina el elemento coincidente con el selector del arbol DOM. |
| `cryptoDigest` | `(algorithm: string, data: string) => Promise<Result<string, WebError>>` | Calcula un resumen criptográfico en hexadecimal mediante Web Crypto API; los contextos no compatibles y los fallos devuelven errores estructurados. |
| `cryptoRandomBytes` | `(length: i32) => string` | Genera bytes aleatorios criptograficamente seguros en cadena hexadecimal. |
| `formatNumber` | `(value: f64, locale?: string, currency?: string) => string` | Da formato a un valor numerico con reglas de internacionalizacion. |
| `formatDateTime` | `(epochMs: f64, locale?: string, dateStyle?: string) => string` | Da formato a una marca de tiempo en representacion localizada. |
| `formatRelativeTime` | `(value: f64, unit: string, locale?: string) => string` | Da formato a diferencia de tiempo relativo usando Intl.RelativeTimeFormat. |
| `getDevicePixelRatio` | `() => f64` | Devuelve el multiplicador de resolucion de relacion de pixeles del dispositivo. |
| `isTouchDevice` | `() => boolean` | Detecta si el hardware del dispositivo admite interacciones tactiles. |
| `idbGetAllKeys` | `() => Promise<Result<string[], WebError>>` | Recupera todas las claves del almacén compartido `tyrus_storage_db/keyval` o devuelve un error estructurado. |
| `idbCount` | `() => Promise<Result<i32, WebError>>` | Cuenta los registros del almacén compartido `tyrus_storage_db/keyval` o devuelve un error estructurado. |
| `compressString` | `(data: string, format?: string) => Promise<Result<string, WebError>>` | Comprime texto con CompressionStream y devuelve base64; las API y formatos no compatibles y los fallos devuelven errores estructurados. |
| `decompressString` | `(base64Data: string, format?: string) => Promise<Result<string, WebError>>` | Descomprime texto base64 con DecompressionStream; los datos no válidos, las API o formatos no compatibles y los fallos devuelven errores estructurados. |
| `requestPointerLock` | `(selector: string) => Promise<Result<boolean, WebError>>` | Solicita el bloqueo de captura del puntero; las API no compatibles, los selectores no válidos, los elementos ausentes o la falta de activación del usuario devuelven errores estructurados. |
| `exitPointerLock` | `() => void` | Libera el bloqueo de captura de puntero activo. |
| `isPointerLocked` | `() => boolean` | Comprueba si el bloqueo de puntero esta activo en algun elemento. |
| `getGamepadCount` | `() => i32` | Devuelve el recuento de gamepads de hardware conectados actualmente. |
| `scrollToElement` | `(selector: string, behavior?: string) => void` | Desplaza la ventana grafica para enfocar el elemento coincidente. |
| `encodeUriComponent` | `(val: string) => string` | Codifica un componente de URI escapando todos los delimitadores no alfanumericos. |
| `decodeUriComponent` | `(val: string) => string` | Decodifica un componente de URI previamente codificado de vuelta a sus caracteres originales. |
| `getReferrer` | `() => string` | Devuelve la URL del documento de referencia que enlazo a la pagina actual. |
| `sleep` | `(ms: i32) => Promise<void>` | Pausa la ejecucion asincrona durante el numero especificado de milisegundos. |
| `playAudio` | `(url: string) => Promise<Result<void, WebError>>` | Reproduce un recurso de audio directamente desde una URL mediante la API de Audio HTML; la falta de soporte, el autoplay denegado, las URL no válidas y los fallos de reproducción devuelven errores estructurados. `stopAllAudio` y el descarte del owner detienen la reproducción iniciada por esta función. |
| `scrollToTop` | `() => void` | Desplaza suavemente la ventana hasta la parte superior absoluta (scrollY: 0). |
| `scrollToBottom` | `() => void` | Desplaza suavemente la ventana hasta el final del cuerpo del documento. |
| `setDocumentFavicon` | `(url: string) => void` | Actualiza o crea el enlace del icono (favicon) en el encabezado de la pagina. |
| `getConnectionEffectiveType` | `() => string` | Devuelve la velocidad efectiva de la conexion de red (como 4g, 3g, 2g). |
| `getConnectionSaveData` | `() => boolean` | Comprueba si el usuario ha habilitado el modo de ahorro de datos en su conexion. |
| `isWebGlSupported` | `() => boolean` | Comprueba si el entorno del navegador admite renderizado WebGL por hardware. |
| `isWebGpuSupported` | `() => boolean` | Comprueba si el motor del navegador admite graficos WebGPU de ultima generacion. |
| `isWasmSupported` | `() => boolean` | Comprueba si la ejecucion de WebAssembly es compatible de forma nativa. |
| `isServiceWorkerSupported` | `() => boolean` | Comprueba si los Service Workers en segundo plano y las funciones PWA estan disponibles. |
| `isWebAudioSupported` | `() => boolean` | Comprueba si el contexto de la API Web Audio es compatible. |
| `isIndexedDbSupported` | `() => boolean` | Comprueba si el sistema de base de datos del cliente IndexedDB esta disponible. |
| `isLocalStorageSupported` | `() => boolean` | Comprueba si el localStorage persistente es accesible sin restricciones de seguridad. |
| `isSessionStorageSupported` | `() => boolean` | Comprueba si el sessionStorage vinculado a la pestana es accesible. |
| `isNotificationsSupported` | `() => boolean` | Comprueba si las notificaciones push de escritorio y moviles son compatibles. |
| `isGeolocationSupported` | `() => boolean` | Comprueba si los sensores de posicionamiento geografico del dispositivo estan disponibles. |
| `onClickOutside` | `(selector: string, handler: () => void) => () => void` | Escucha clics fuera del elemento coincidente devolviendo funcion de limpieza. |
| `onHover` | `(selector: string, onEnter: () => void, onLeave: () => void) => () => void` | Escucha eventos de entrada y salida del raton en el elemento coincidente. |
| `createInfiniteScroll` | `(selector: string, onLoadMore: () => void, distance?: i32) => () => void` | Observa el desplazamiento del contenedor para activar paginacion automatica. |
| `escapeHtml` | `(raw: string) => string` | Escapa caracteres HTML especiales para evitar ataques de inyeccion XSS. |
| `unescapeHtml` | `(escaped: string) => string` | Decodifica una pasada de las entidades `amp`, `lt`, `gt`, `quot` y `#039` a texto. |
| `stripHtml` | `(html: string) => string` | Elimina todas las etiquetas HTML devolviendo contenido de texto limpio. |
| `truncate` | `(text: string, maxLength: i32, suffix?: string) => string` | Trunca el texto a un máximo de `maxLength` unidades UTF-16, incluido el sufijo. |
| `slugify` | `(text: string) => string` | Convierte texto en un slug URL en minúsculas y pliega diacríticos latinos comunes. |
| `hexToRgb` | `(hex: string) => string` | Convierte un color hexadecimal válido de tres o seis dígitos a CSS `rgb`; la entrada inválida devuelve negro. |
| `rgbToHex` | `(r: i32, g: i32, b: i32) => string` | Convierte componentes enteros rojo, verde y azul a codigo de color hexadecimal. |
| `isDarkColor` | `(hex: string) => boolean` | Calcula la luminancia percibida de un color hexadecimal válido de tres o seis dígitos; la entrada inválida devuelve `false`. |
| `adjustBrightness` | `(hex: string, percent: i32) => string` | Ajusta el brillo de un color hexadecimal válido de tres o seis dígitos; la entrada inválida devuelve negro. |
| `downloadBlob` | `(content: string, filename: string, mimeType?: string) => void` | Activa la descarga de archivos en el navegador a partir de texto. |
| `setElementStyles` | `(selector: string, stylesJson: string) => void` | Aplica multiples estilos CSS a la vez en el elemento mediante diccionario JSON. |
| `getElementScroll` | `(selector: string) => string` | Devuelve posiciones de desplazamiento del contenedor como JSON con coordenadas x e y. |
| `setElementScroll` | `(selector: string, x: i32, y: i32, behavior?: string) => void` | Desplaza un elemento contenedor especifico hasta las coordenadas indicadas. |
| `isPictureInPictureSupported` | `() => boolean` | Comprueba si el modo Picture-in-Picture de video esta habilitado por el navegador. |
| `isPictureInPictureActive` | `() => boolean` | Comprueba si algun elemento de video se esta reproduciendo en Picture-in-Picture. |
| `copyElementText` | `(selector: string) => Promise<Result<boolean, WebError>>` | Lee el contenido textual del elemento y lo copia al portapapeles; los errores de selector, compatibilidad, seguridad, permisos y navegador se devuelven como `WebError`. |
| `stopAllAudio` | `() => void` | Pausa los elementos de audio de la página y detiene los osciladores sintetizados y los recursos de audio iniciados por `tyrus:web`. |
| `createSpring` | `(initial: f64, stiffness?: f64, damping?: f64) => [f64, (target: f64) => void]` | Crea un muelle fisico reactivo que rastrea un valor numerico objetivo. |
| `createTween` | `(initial: f64, durationMs?: f64, easing?: string) => [f64, (target: f64) => void]` | Crea una senal de interpolacion numerica suave con transicion configurable. |
| `createDraggable` | `(selector: string, onDrag: (x: f64, y: f64) => void) => () => void` | Vincula oyentes de arrastre con puntero y emite deltas relativos. |
| `createSwipe` | `(selector: string, threshold: f64, onSwipe: (direction: string) => void) => () => void` | Detecta gestos de deslizamiento tactil emitiendo direccion izquierda, derecha, arriba o abajo. |
| `createFocusTrap` | `(selector: string) => () => void` | Restringe navegacion por Tab dentro de contenedor modal con restauracion automatica. |
| `createFloating` | `(refSelector: string, floatSelector: string, placement?: string) => void` | Posiciona menu desplegable o tooltip flotante con deteccion de colisiones. |
| `lockScroll` | `() => void` | Bloquea desplazamiento del cuerpo del documento compensando el ancho de la barra. |
| `unlockScroll` | `() => void` | Restaura el desplazamiento del cuerpo del documento y el espaciado original. |
| `measureElement` | `(selector: string) => string` | Devuelve dimensiones del rectangulo delimitador del elemento como JSON. |
| `getAudioFrequencyData` | `(fftSize?: i32) => string` | Devuelve las primeras 16 bandas de frecuencia del analizador Web Audio como JSON; lee un medidor de micrófono activo o, en su defecto, el analizador de audio sintetizado compartido. El tamaño solicitado se normaliza a una potencia de dos admitida entre 32 y 2048; los estados no válidos o sin analizador devuelven `[]`. |
| `getNetworkType` | `() => string` | Devuelve el tipo de conexion de red activa (wifi, cellular, ethernet, unknown). |
| `createHistoryState` | `(key: string, value: string) => void` | Actualiza o almacena par clave-valor directamente en el estado del historial. |
| `createPinchZoom` | `(selector: string, onScale: (scale: f64) => void) => () => void` | Detecta gestos de pellizco multitactil e informa el factor de escala relativo. |
| `createHotkeys` | `(combo: string, handler: () => void) => () => void` | Registra combinacion de atajo de teclado global con funcion de limpieza. |
| `createFps` | `(onFps: (fps: i32) => void) => () => void` | Mide la tasa de cuadros de renderizado y reporta FPS cada segundo. |
| `createIdleTimer` | `(timeoutMs: i32, onIdle: () => void, onActive?: () => void) => () => void` | Activa callback de inactividad tras duracion especificada sin interaccion. |
| `createLongPress` | `(selector: string, delayMs: i32, onLongPress: () => void) => () => void` | Detecta gesto de pulsacion prolongada en el elemento objetivo. |
| `createPageLeave` | `(onLeave: () => void) => () => void` | Activa callback cuando el cursor sale por el limite superior del documento. |
| `createSound` | `(freq: f64, durationMs: f64, waveType?: string) => void` | Sintetiza tono de oscilador de audio personalizado con frecuencia y onda configurables. |
| `isPrerender` | `() => boolean` | Comprueba si el documento se esta ejecutando en modo de prerenderizado. |
| `getPreferredLanguages` | `() => string[]` | Devuelve lista de idiomas preferidos del usuario en orden de prioridad. |
| `createSignalHistory` | `<T>(initial: T, capacity?: i32) => [T, (val: T) => void, () => void, () => void, () => boolean, () => boolean]` | Proporciona seguimiento de estado con historial nativo de deshacer y rehacer para senales. |
| `createTilt` | `(selector: string, maxAngle?: f64) => () => void` | Aplica efeito de inclinacion 3D interactivo en el raton con restablecimiento suave. |
| `createRipple` | `(selector: string, color?: string) => () => void` | Dispara animacion de ondulacion visual dinamica en el punto exacto de contacto. |
| `createAudioOscillator` | `(freq: f64, waveType?: string) => (newFreq: f64) => void` | Genera onda de audio sintetizada continua con control de frecuencia en tiempo real. |
| `prefetchOnHover` | `(selector: string, url: string, delayMs?: i32) => () => void` | Precarga predictivamente recursos de enlaces al pasar el raton para anular latencia. |
| `createInteractionTelemetry` | `(componentName: string, onSample: (metricJson: string) => void) => () => void` | Recopila telemetria de interaccion de usuarios reales y latencia de clics. |
| `createCanvasRecorder` | `(canvasSelector: string, mimeType?: string) => (action: string) => Promise<Result<string, WebError>>` | Graba animación de canvas HTML5 en un flujo de video, devuelve una URL blob de descarga e informa errores de configuración, estado, grabación y codificación. El owner detiene las pistas activas al descartarse. |
| `createAdaptiveRate` | `(baseIntervalMs: i32, onTick: () => void) => () => void` | Usa 2,5 veces el intervalo base cuando la batería está por debajo del 20 % y no se está cargando; al descartarlo cancela el trabajo pendiente, incluso una consulta de batería en curso. |
| `isLowPowerMode` | `() => boolean` | Usa la preferencia de movimiento reducido como indicación; no detecta batería ni el modo de energía del sistema operativo. |
| `cryptoHmacSha256` | `(key: string, message: string) => Promise<Result<string, WebError>>` | Genera un resumen de autenticación HMAC SHA-256 en hexadecimal mediante Web Crypto API; los contextos no compatibles y los fallos de firma devuelven errores estructurados. |
| `secureErase` | `(selector: string) => void` | Limpia y borra entradas sensibles de formularios y contrasenas de la memoria y DOM. |
| `computeMetrics` | `(numbersJson: string) => string` | Calcula métricas estadísticas (media, desviación estándar, mínimo, máximo, mediana, p95, p99) en JSON, omite valores no finitos y usa percentiles por el método nearest-rank. Las entradas no válidas o vacías devuelven `{}`. |
| `createSyncedStore` | `(key: string, initialJson: string, onSync: (data: string) => void) => (data: string) => void` | Se inicializa con el valor persistido o `initialJson`, sincroniza las actualizaciones mediante BroadcastChannel con el evento `storage` como alternativa y libera los listeners y canales asociados al owner al descartarlo. |
| `serializeSignalSnapshot` | `() => string` | Serializa el estado de todas las senales reactivas registradas en cadena JSON. |
| `restoreSignalSnapshot` | `(snapshotJson: string) => void` | Restaura valores de senales reactivas desde una instantanea JSON previa de forma atomica. |
| `createScrollProgress` | `(onProgress: (percent: f64) => void, selector?: string) => () => void` | Calcula continuamente el porcentaje de desplazamiento para barras de lectura. |
| `createMachine` | `(configJson: string) => (event: string) => string` | Crea una maquina de estados finitos declarativa con senales y transiciones. |
| `createForm` | `(initialValuesJson: string) => (action: string, payload?: string) => string` | Controlador reactivo con valores seguros, errores, campos tocados, validez, reinicio y estado de envío. |
| `createFieldValidator` | `(ruleName: string, param?: string) => (val: string) => string` | Regla de validacion componible que devuelve mensaje de error o cadena vacia. |
| `createSortableList` | `(containerSelector: string, onReorder: (from: i32, to: i32) => void) => () => void` | Reordenacion de lista mediante arrastrar y soltar con callback de nuevos indices y limpieza. |
| `createKeyframeAnimation` | `(selector: string, keyframesJson: string, optionsJson?: string) => (cmd: string) => void` | Controlador de reproduccion Web Animations API (WAAPI) con play, pause, reverse y cancel. |
| `createPanZoom` | `(containerSelector: string, optionsJson?: string) => () => void` | Lienzo interactivo de desplazamiento y zoom con arrastre de cursor y rueda del raton. |
| `createPeerConnection` | `(configJson: string, onIceCandidate: (c: string) => void, onTrack: (t: string) => void) => (action: string, payload?: string) => Promise<Result<string, WebError>>` | Conexión WebRTC para ofertas, respuestas, descripciones remotas, candidatos ICE y cierre; configuración no válida, API no compatible, acción no válida y errores de negociación devuelven errores estructurados. |
| `getDeviceHeading` | `() => f64` | Devuelve el rumbo magnético más reciente de la brújula en grados de 0.0 a 360.0. Al llamarse bajo un owner activo, comparte un listener de orientación y lo elimina al descartar el último owner; fuera de un owner, devuelve la lectura actual sin suscribirse al evento. |
| `calculateGeoDistance` | `(lat1: f64, lon1: f64, lat2: f64, lon2: f64) => f64` | Calcula distancia geodesica entre dos coordenadas en metros mediante la formula de Haversine. |
| `createFileDropZone` | `(selector: string, onFiles: (manifestJson: string) => void) => () => void` | Zona para soltar archivos extrayendo nombres, tamanos y tipos MIME. |
| `clipboardWriteBlob` | `(blobData: string, mimeType: string) => Promise<Result<boolean, WebError>>` | Escribe contenido multimedia o imagenes directamente en el portapapeles mediante Async Clipboard API; la falta de compatibilidad y los errores de escritura se devuelven como `WebError`. |
| `takePhoto` | `(videoSelector: string) => string` | Captura instantanea de fotograma de elemento de video webcam a PNG data URL. |
| `getAudioInputVolume` | `(meterId: string) => f64` | Devuelve la última muestra RMS del medidor de entrada activo correspondiente, entre 0.0 y 1.0; devuelve cero antes de la primera muestra o si no hay un medidor correspondiente. |
| `createAudioInputMeter` | `(meterId: string, onVolume: (volume: f64) => void, onError?: (errorName: string) => void) => () => void` | Solicita acceso al micrófono, informa muestras RMS normalizadas y devuelve una función de limpieza que detiene las pistas, el ciclo de animación y AudioContext; informa nombres de errores del navegador, incluido `NotSupportedError`, y debe llamarse por un gesto del usuario en un contexto seguro. |
| `stopAudioInputMeter` | `(meterId: string) => void` | Detiene y libera el medidor de micrófono activo con este identificador; es seguro llamarla cuando no hay un medidor correspondiente activo. |
| `isFoldableDevice` | `() => boolean` | Detecta dispositivos de pantalla dual y plegables mediante media queries CSS screen-spanning. |
| `isHdrSupported` | `() => boolean` | Comprueba si la pantalla actual soporta contenido de alto rango dinamico (HDR). |
| `getDisplayRefreshRate` | `() => Promise<i32>` | Mide la frecuencia de actualización de la pantalla en hercios mediante muestreo de fotogramas y devuelve `60` cuando el navegador no proporciona `requestAnimationFrame`. |
| `resizeImage` | `(dataUrl: string, maxW: i32, maxH: i32, quality?: f64) => Promise<Result<string, WebError>>` | Redimensiona la imagen en el cliente mediante canvas HTML5 preservando la proporción o devuelve un error estructurado de decodificación, dimensiones, canvas o transformación. |
| `cropImage` | `(dataUrl: string, x: i32, y: i32, w: i32, h: i32) => Promise<Result<string, WebError>>` | Recorta una región rectangular de la imagen en el cliente y genera una PNG data URL o devuelve un error estructurado de decodificación, límites, canvas o transformación. |
| `getVisualViewportHeight` | `() => f64` | Devuelve altura exacta del visual viewport compensando teclado virtual en moviles. |
| `isVirtualKeyboardOpen` | `() => boolean` | Detecta si el teclado virtual en pantalla esta visible actualmente. |
| `observeElementSize` | `(selector: string, onResize: (w: f64, h: f64) => void) => () => void` | Observa cambios de dimensiones de elemento mediante ResizeObserver con limpieza automatica. |
| `observeElementVisibility` | `(selector: string, onVisibility: (visible: boolean) => void) => () => void` | Observa interseccion del elemento con el viewport mediante IntersectionObserver con descarte. |
| `getMemoryUsageInfo` | `() => string` | Devuelve metricas de heap JS (usado, total y limite de heap) en cadena JSON. |
| `showModalDialog` | `(selector: string) => void` | Abre elemento nativo HTML5 dialog como dialogo modal con fondo oscurecido. |
| `closeModalDialog` | `(selector: string) => void` | Cierra elemento nativo HTML5 dialog. |
| `isModalDialogOpen` | `(selector: string) => boolean` | Comprueba si el elemento nativo HTML5 dialog esta actualmente abierto. |
| `createVirtualList` | `(containerSelector: string, totalCount: i32, itemHeight: i32, onRangeChange: (start: i32, end: i32) => void) => () => void` | Virtualiza listas extensas renderizando solo elementos de la ventana visible por scroll. |
| `createLazyImage` | `(selector: string, placeholderUrl?: string) => () => void` | Carga imagenes bajo demanda cuando son visibles en el viewport con marcador difuminado. |
| `createSkeleton` | `(selector: string, animationType?: string) => () => void` | Inyecta animacion de carga de esqueleto (shimmer o pulse) en el elemento destino. |
| `runWorkerTask` | `(workerScriptUrl: string, payloadJson: string) => Promise<Result<string, WebError>>` | Despacha una tarea a un Web Worker dedicado y devuelve el resultado JSON o un error estructurado del worker. |
| `createWorkerPool` | `(workerScriptUrl: string, poolSize?: i32) => (taskPayload: string) => Promise<Result<string, WebError>>` | Gestiona un pool round-robin de Web Workers reutilizables; los fallos se resuelven como `Err(WebError)`. |
| `createSpeechRecognizer` | `(lang: string, onResult: (text: string, isFinal: boolean) => void) => (cmd: string) => void` | Controla reconocimiento de voz Web Speech API con comandos start, stop y abort; desconecta el handler de resultados e ignora resultados después de descartar su owner. |
| `speakText` | `(text: string, lang?: string, pitch?: f64, rate?: f64) => void` | Sintetiza voz hablada a partir de texto mediante la API Web Speech SpeechSynthesis. |
| `createSpatialAudio` | `(audioSelector: string, x: f64, y: f64, z: f64) => (newX: f64, newY: f64, newZ: f64) => void` | Configura panner de audio 3D espacializado posicionando fuentes sonoras en espacio virtual. |
| `createBarcodeScanner` | `(videoSelector: string, onDetected: (code: string) => void) => () => void` | Escanea continuamente códigos QR y de barras desde la transmisión de video con BarcodeDetector; ignora resultados recibidos después de la limpieza. |
| `extractDominantColor` | `(dataUrl: string) => Promise<Result<string, WebError>>` | Muestrea pixeles de data URL de imagen y extrae codigo hex del color RGB dominante. |
| `createGamepad` | `(gamepadIndex?: i32) => () => string` | Consulta posiciones de ejes y botones de gamepad conectado como cadena JSON. |
| `vibrateDevicePattern` | `(patternCsv: string) => boolean` | Dispara patron complejo de pulsos de vibracion en dispositivos moviles compatibles. |
| `createWheelZoom` | `(selector: string, onZoom: (factor: f64) => void) => () => void` | Captura eventos de desplazamiento de rueda del raton calculando factor de zoom suavizado. |
| `createBroadcastChannel` | `(channelName: string, onMessage: (msg: string) => void) => (msg: string) => void` | Establece canal de comunicacion entre pestanas transmitiendo mensajes en el mismo origen. |
| `createSharedWorker` | `(scriptUrl: string, onMessage: (msg: string) => void) => (msg: string) => void` | Conecta con hilo de worker compartido accesible entre multiples pestanas o ventanas. |
| `getBatteryStatus` | `() => Promise<Result<string, WebError>>` | Devuelve el estado de la batería como JSON o un error estructurado de compatibilidad o lectura. |
| `getEffectiveBandwidth` | `() => f64` | Devuelve velocidad estimada de bajada de la red en megabits por segundo (Mbps). |
| `getRoundTripTime` | `() => i32` | Devuelve tiempo estimado de ida y vuelta (RTT) de latencia de red en milisegundos. |
| `createA11yAnnouncer` | `() => (message: string, politeness?: string) => void` | Crea region live de accesibilidad para lectores de pantalla con actualizaciones dinamicas. |
| `trapFocusWithin` | `(selector: string) => () => void` | Atrapa navegacion de foco de teclado estrictamente dentro de un contenedor modal. |
| `createClickRipple` | `(selector: string) => () => void` | Vincula animacion de onda ripple al elemento interactivo en respuesta al clic. |
| `supportsCssSelector` | `(selector: string) => boolean` | Valida si el motor CSS del navegador soporta nativamente el selector indicado. |
| `getScrollbarWidth` | `() => f64` | Mide anchura de la barra de desplazamiento del sistema en pixeles via elemento invisible. |
| `scrollIntoViewSmooth` | `(selector: string, block?: string) => void` | Desplaza viewport suavemente para alinear elemento destino al inicio, centro o base. |
| `createScrollSpy` | `(headingsSelector: string, onActive: (activeId: string) => void) => () => void` | Rastrea desplazamiento de pagina resaltando el identificador de seccion de navegacion activa. |
| `createVirtualScrollWindow` | `(totalCount: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32) => string` | Calcula offsets e indices de corte para scroll virtual devolviendo inicio, fin y alturas en JSON. |
| `createMediaQueryList` | `(query: string, onChange: (matches: boolean) => void) => () => void` | Escucha cambios de coincidencia de media queries CSS con disparo inicial y descarte de eventos. |
| `createEyeDropperPicker` | `() => Promise<Result<string, WebError>>` | Abre la herramienta EyeDropper del navegador y devuelve un color o un error estructurado de compatibilidad, contexto, cancelación u operación. |
| `isEyeDropperAvailable` | `() => boolean` | Comprueba si la API EyeDropper de captura de color en pantalla esta soportada nativamente. |
| `createAudioVisualizer` | `(audioSelector: string, canvasSelector: string, mode?: string) => () => void` | Conecta analizador Web Audio con canvas HTML renderizando barras de frecuencia en tiempo real. |
| `captureElementScreenshot` | `(selector: string) => Promise<Result<string, WebError>>` | Renderiza un subárbol del DOM como data URL PNG o devuelve un error estructurado de selector, DOM, canvas, límite de dimensiones o renderizado; las capturas se limitan a 16.384 píxeles por lado y 64 megapíxeles. |
| `keepScreenAwake` | `(enable: boolean) => Promise<Result<boolean, WebError>>` | Solicita o libera Screen Wake Lock; API no compatible, contexto no seguro y errores de solicitud o liberación devuelven errores estructurados. |
| `isScreenWakeLockSupported` | `() => boolean` | Comprueba si la API Screen Wake Lock esta soportada por el sistema operativo y navegador. |
| `sendBeaconData` | `(url: string, payload: string) => boolean` | Transmite telemetria y analitica de forma asincrona y confiable mediante navigator.sendBeacon. |
| `createSystemNotification` | `(title: string, body?: string, iconUrl?: string) => Promise<Result<boolean, WebError>>` | Muestra una notificación; permiso denegado, API no compatible, título no válido y errores del navegador devuelven errores estructurados. |
| `createWebShareTarget` | `(title: string, text?: string, url?: string) => Promise<Result<boolean, WebError>>` | Abre el panel nativo para compartir; API no compatible, cancelación del usuario y errores del navegador devuelven errores estructurados. |
| `isWebShareSupported` | `() => boolean` | Comprueba si la Web Share API nativa esta disponible en el entorno de ejecucion actual. |
| `setDocumentCssVariable` | `(name: string, value: string, selector?: string) => void` | Establece variable CSS personalizada dinamicamente en el elemento raiz o selector indicado. |
| `createDebounceDispatcher` | `(delayMs: i32, onTrigger: (arg: string) => void) => (arg: string) => void` | Pospone ejecucion de eventos de cadena hasta que transcurra periodo de inactividad en milisegundos. |
| `createThrottleDispatcher` | `(intervalMs: i32, onTrigger: (arg: string) => void) => (arg: string) => void` | Limita tasa de eventos de cadena ejecutando a lo sumo una vez por intervalo de milisegundos. |
| `createWebSocketClient` | `(url: string, onOpen: () => void, onMessage: (msg: string) => void, onClose: () => void) => (msg: string) => void` | Gestiona conexion bidireccional WebSocket persistente con eventos de ciclo de vida y emision. |
| `isTouchScreenDevice` | `() => boolean` | Detecta si el dispositivo cuenta con hardware de entrada tactil via navigator.maxTouchPoints. |
| `createIndexedDbClient` | `(dbName: string, storeName: string) => (action: string, key?: string, value?: string) => Promise<Result<string, WebError>>` | Cliente clave-valor asíncrono de IndexedDB; las lecturas y mutaciones correctas devuelven `Ok`, incluido `Ok("")` cuando no hay valor, mientras que la configuración o acción inválida y los fallos del navegador devuelven un `Err` estructurado; crea una tienda ausente al actualizar la versión de la base de datos, cierra cada conexión de transacción y reintenta los conflictos de versión causados por actualizaciones simultáneas. |
| `createPointerLock` | `(selector: string, onMove: (dx: f64, dy: f64) => void) => () => void` | Bloquea cursor del raton dentro de elemento para movimiento 3D y control preciso de canvas. |
| `isPointerLockActive` | `() => boolean` | Comprueba si el bloqueo de cursor del raton se encuentra activo en algun elemento. |
| `createIdleCallback` | `(onIdle: (timeRemaining: f64) => void, timeoutMs?: i32) => () => void` | Pospone tareas de baja prioridad a periodos inactivos del navegador via requestIdleCallback. |
| `createNetworkBandwidthSampler` | `(onSample: (mbps: f64) => void) => () => void` | Monitoriza cambios en velocidad de bajada de red emitiendo estimaciones en megabits por segundo. |
| `createUrlSearchParams` | `(queryString: string) => (action: string, key?: string, value?: string) => string` | Modifica parametros de consulta URL admitiendo get, set, has, delete y serializacion. |
| `createScrollToOffset` | `(selector: string, top: i32, left?: i32, smooth?: boolean) => void` | Desplaza contenedor o documento a coordenadas de pixel exactas con animacion suave opcional. |
| `createHighlightSearch` | `(selector: string, term: string, highlightClass?: string) => () => void` | Resalta coincidencias de texto buscado dentro de elemento del DOM con limpieza automatica. |
| `createIntersectionObserverRatio` | `(selector: string, onRatio: (ratio: f64) => void) => () => void` | Observa cambios en la tasa de interseccion del elemento llamando callback con visibilidad normalizada. |
| `createClipboardListener` | `(onPaste: (text: string) => void) => () => void` | Escucha eventos globales de pegar y extrae el texto del portapapeles con limpieza. |
| `createFileDropReader` | `(selector: string, onRead: (fileName: string, content: string) => void) => () => void` | Gestiona arrastrar y soltar archivos leyendo archivos de texto arrastrados de forma asincrona. |
| `createBeforeUnloadPrompt` | `(message: string, isDirty: () => boolean) => () => void` | Intercepta beforeunload de la ventana solicitando confirmacion si existen cambios no guardados. |
| `isOnlineConnection` | `() => boolean` | Devuelve booleano indicando si el navegador tiene conectividad activa a internet. |
| `createFontLoader` | `(fontFamily: string, fontUrl: string) => Promise<Result<boolean, WebError>>` | Carga y registra una fuente web; API no compatible, entrada no válida y errores de carga devuelven `WebError`. |
| `isFontAvailable` | `(fontFamily: string) => boolean` | Comprueba si la familia de fuentes especificada esta disponible y cargada en el documento. |
| `createCookieStore` | `(cookieName: string) => (action: string, value?: string, maxAgeSecs?: i32) => string` | Proporciona un descriptor de cookie con nombres y valores codificados por porcentaje; `has` devuelve la cadena `true` o `false`, y los valores almacenados malformados devuelven una cadena vacía. |
| `createDomMutationWatcher` | `(selector: string, onMutation: (mutatedCount: i32) => void) => () => void` | Observa mutaciones de hijos y atributos en el DOM del elemento notificando conteo de mutaciones. |
| `getDeviceCpuCores` | `() => i32` | Devuelve el número de procesadores lógicos de `navigator.hardwareConcurrency` o `0` cuando el valor no está disponible. |
| `createWorkerTaskQueue` | `(workerUrl: string, concurrency?: i32) => (taskPayload: string) => Promise<Result<string, WebError>>` | Despacha tareas paralelas mediante Web Workers y comunica fallos con `Result`. |
| `createPageVisibilityTracker` | `(onVisible: () => void, onHidden: () => void) => () => void` | Rastrea visibilidad de pagina ejecutando callbacks cuando la pestana pasa a visible u oculta. |
| `createScreenOrientationLock` | `(orientation: string) => Promise<Result<boolean, WebError>>` | Bloquea la orientación de pantalla en vertical u horizontal o devuelve un error estructurado del navegador. |
| `unlockScreenOrientationLock` | `() => void` | Desbloquea orientacion de pantalla devolviendo el control a la rotacion automatica del sistema. |
| `createCssClassToggle` | `(selector: string, className: string, when: boolean) => void` | Alterna condicionalmente clase CSS en elemento DOM correspondiente segun booleano. |
| `createHoverCard` | `(targetSelector: string, cardSelector: string, delayMs?: i32) => () => void` | Controla visibilidad de tarjeta emergente al pasar el cursor con retraso configurable. |
| `createLongPressListener` | `(selector: string, delayMs: i32, onLongPress: () => void) => () => void` | Detecta una pulsación sostenida del mouse o táctil; el movimiento, la liberación, la cancelación táctil, la cancelación del puntero, la eliminación del owner o la función devuelta cancelan el trabajo pendiente. Se admite un retraso de `0`. |
| `createClickAwayListener` | `(targetSelector: string, onClickAway: () => void) => () => void` | Ejecuta el callback al hacer clic fuera del objetivo y respeta las rutas compuestas de eventos en Shadow DOM abierto. |
| `createSessionStorageStore` | `(key: string, initialValue: string) => (action: string, val?: string) => string` | Crea descriptor de acceso reactivo a session storage con acciones get, set, delete y clear. |
| `createLocalStorageStore` | `(key: string, initialValue: string) => (action: string, val?: string) => string` | Crea descriptor de acceso reactivo a local storage con acciones get, set, delete y clear. |
| `createFpsMeter` | `(onFpsUpdate: (fps: i32) => void) => () => void` | Mide tasa de fotogramas de renderizado mediante requestAnimationFrame emitiendo fotogramas por segundo. |
| `createFocusTrapContainer` | `(containerSelector: string) => () => void` | Mueve el foco al contenedor, recorre los elementos enfocables actuales con Tab y Shift+Tab, hace enfocable temporalmente un contenedor vacío, restaura el foco anterior al descartarlo y elimina su listener con el owner. |
| `createSmoothScrollTop` | `(smooth?: boolean) => void` | Desplaza ventana o documento principal suave o instantaneamente hacia la parte superior. |
| `createSmoothScrollBottom` | `(smooth?: boolean) => void` | Desplaza ventana o documento principal suave o instantaneamente hacia la parte inferior. |
| `createDynamicFavicon` | `(emojiOrUrl: string) => void` | Actualiza dinamicamente el favicon del documento con URL de imagen o emoji renderizado en canvas. |

## Contexto Reactivo y Stores

`createContext` devuelve un getter y setter reactivos para un único valor. Funciona como un par de señal y no crea un árbol de proveedores y consumidores. `createStore` acepta un objeto simple o array y devuelve un proxy envuelto en profundidad junto con un actualizador superficial por valor; los valores anidados que no sean objetos simples o arrays permanecen sin proxy. Las lecturas dentro de una computación activa se suscriben a la store, por lo que las asignaciones y eliminaciones en cualquier nivel de anidamiento notifican a esa computación. El seguimiento de la store usa actualmente una única versión compartida, así que una mutación puede volver a ejecutar computaciones que leen propiedades no relacionadas de la misma store.

```tyrus
import { createContext, createStore, effect } from "tyrus:web";

interface Settings {
    user: { name: string };
}

let [theme, setTheme] = createContext("light");
let [settings] = createStore<Settings>({ user: { name: "Ada" } });

effect((): void => {
    print(theme() + ": " + settings.user.name);
});

setTheme("dark");
settings.user.name = "Grace";
```

## Ciclo de vida de los owners de componentes

Cada componente funcional renderizado pertenece al owner de la rama del DOM que lo creó. Al reemplazar o quitar una rama de `<Show>`, `<Switch>` o `<Dynamic>`, se descartan sus effects y callbacks de cleanup; al seleccionarla de nuevo se crea un owner nuevo y un estado local nuevo para sus signals. Un `<For>` con clave conserva el owner y el estado local del componente de un elemento con la misma clave mientras actualiza sus props y su índice; al quitar la clave se descarta el owner. Las listas sin clave tratan las posiciones como identidad de los elementos y pueden reutilizar el estado por posición.

## Resultados estructurados de operaciones del navegador

`getCurrentPosition`, `getBattery`, `requestWakeLock`, `releaseWakeLock`, `registerServiceWorker` y `unregisterServiceWorker` se resuelven con `Ok(value)` cuando tienen éxito y `Err(WebError)` cuando fallan; los errores recuperables no rechazan estas Promises. `WebError.code` es estable para la lógica del programa: geolocalización usa `ERR_WEB_GEOLOCATION_UNSUPPORTED`, `ERR_WEB_GEOLOCATION_SECURE_CONTEXT`, `ERR_WEB_GEOLOCATION_PERMISSION_DENIED`, `ERR_WEB_GEOLOCATION_TIMEOUT` y `ERR_WEB_GEOLOCATION_FAILED`; batería usa `ERR_WEB_BATTERY_UNSUPPORTED` y `ERR_WEB_BATTERY_READ_FAILED`; Wake Lock usa `ERR_WEB_WAKE_LOCK_UNSUPPORTED`, `ERR_WEB_WAKE_LOCK_SECURE_CONTEXT`, `ERR_WEB_WAKE_LOCK_REQUEST_FAILED`, `ERR_WEB_WAKE_LOCK_ABORTED` y `ERR_WEB_WAKE_LOCK_RELEASE_FAILED`; Service Worker usa `ERR_WEB_SERVICE_WORKER_UNSUPPORTED`, `ERR_WEB_SERVICE_WORKER_SECURE_CONTEXT`, `ERR_WEB_SERVICE_WORKER_REGISTER_FAILED` y `ERR_WEB_SERVICE_WORKER_UNREGISTER_FAILED`. El helper JSON heredado `getBatteryStatus` también devuelve `Result<string, WebError>`; su cadena JSON de éxito usa los mismos códigos de error de batería. Pantalla completa usa `ERR_WEB_FULLSCREEN_UNSUPPORTED`, `ERR_WEB_FULLSCREEN_SECURE_CONTEXT`, `ERR_WEB_FULLSCREEN_ABORTED`, `ERR_WEB_FULLSCREEN_REQUEST_FAILED` y `ERR_WEB_FULLSCREEN_EXIT_FAILED`. El uso compartido utiliza `ERR_WEB_SHARE_UNSUPPORTED`, `ERR_WEB_SHARE_SECURE_CONTEXT`, `ERR_WEB_SHARE_ABORTED`, `ERR_WEB_SHARE_PERMISSION_DENIED` y `ERR_WEB_SHARE_FAILED`; los indicadores de aplicación utilizan `ERR_WEB_BADGE_UNSUPPORTED`, `ERR_WEB_BADGE_SECURE_CONTEXT`, `ERR_WEB_BADGE_SET_FAILED` y `ERR_WEB_BADGE_CLEAR_FAILED`. Cache Storage usa `ERR_WEB_CACHE_UNSUPPORTED`, `ERR_WEB_CACHE_SECURE_CONTEXT`, `ERR_WEB_CACHE_PUT_FAILED`, `ERR_WEB_CACHE_MATCH_FAILED` y `ERR_WEB_CACHE_DELETE_FAILED`. EyeDropper usa `ERR_WEB_EYEDROPPER_UNSUPPORTED`, `ERR_WEB_EYEDROPPER_SECURE_CONTEXT`, `ERR_WEB_EYEDROPPER_ABORTED` y `ERR_WEB_EYEDROPPER_FAILED`; la captura de pantalla usa `ERR_WEB_SCREENSHOT_UNSUPPORTED`, `ERR_WEB_SCREENSHOT_INVALID_SELECTOR`, `ERR_WEB_SCREENSHOT_TARGET_NOT_FOUND`, `ERR_WEB_SCREENSHOT_CANVAS_UNAVAILABLE`, `ERR_WEB_SCREENSHOT_DIMENSIONS_INVALID` y `ERR_WEB_SCREENSHOT_RENDER_FAILED`.

Los helpers de IndexedDB usan `ERR_WEB_INDEXEDDB_UNSUPPORTED`, `ERR_WEB_INDEXEDDB_OPEN_FAILED` y `ERR_WEB_INDEXEDDB_TRANSACTION_FAILED`; una ausencia de caché sigue resolviéndose correctamente como una cadena vacía, y los errores de apertura o transacción no se presentan como datos vacíos ni como una escritura correcta. La captura de cámara y micrófono usa `ERR_WEB_MEDIA_UNSUPPORTED`, `ERR_WEB_MEDIA_SECURE_CONTEXT`, `ERR_WEB_MEDIA_PERMISSION_DENIED`, `ERR_WEB_MEDIA_ABORTED` y `ERR_WEB_MEDIA_REQUEST_FAILED`; la captura de pantalla usa los códigos correspondientes con el prefijo `ERR_WEB_DISPLAY_CAPTURE_`. Ambas requieren un contexto seguro y activación del usuario; la captura de pantalla también requiere una nueva elección del usuario en cada solicitud.

`resizeImage`, `cropImage` y `extractDominantColor` devuelven `Promise<Result<string, WebError>>`; los errores al decodificar la imagen o usar canvas ya no devuelven el origen como si la transformación hubiera tenido éxito. Usan `ERR_WEB_IMAGE_CANVAS_UNSUPPORTED`, `ERR_WEB_IMAGE_DECODE_FAILED`, `ERR_WEB_IMAGE_DIMENSIONS_INVALID`, `ERR_WEB_IMAGE_CROP_OUT_OF_BOUNDS`, `ERR_WEB_IMAGE_CANVAS_CONTEXT_UNAVAILABLE`, `ERR_WEB_IMAGE_CANVAS_FAILED` y `ERR_WEB_IMAGE_TRANSFORM_FAILED`, `ERR_WEB_IMAGE_ENCODE_FAILED`, `ERR_WEB_IMAGE_INVALID_SOURCE` y `ERR_WEB_IMAGE_READ_FAILED`. Las dimensiones de transformación se limitan a 16.384 píxeles por lado y 64 megapíxeles para limitar el uso de memoria del navegador. Las coordenadas del recorte deben permanecer dentro de la imagen decodificada.

```tyrus
import { cropImage, WebError } from "tyrus:web";

const cropAvatar = async (): Promise<void> => {
    const result = await cropImage("data:image/png;base64,...", 0, 0, 64, 64);
    match (result) {
        Ok(imageDataUrl) => { print(imageDataUrl); }
        Err(error) => { printError(error.code); }
    }
};
```

`createCanvasRecorder` devuelve `Ok("recording")` al iniciar, `Ok(blobUrl)` al detener y `Ok("")` cuando se llama a `stop` sin una grabación activa. Las llamadas concurrentes a `stop` durante la finalización comparten el mismo resultado y la misma URL blob; se rechaza un nuevo inicio hasta que termine la finalización. Los errores de configuración, inicio duplicado, acción no válida, grabación, codificación, MIME no compatible y descarte del owner devuelven `Err(WebError)` con códigos estables: `ERR_WEB_CANVAS_RECORDER_UNSUPPORTED`, `ERR_WEB_CANVAS_RECORDER_INVALID_SELECTOR`, `ERR_WEB_CANVAS_RECORDER_ELEMENT_NOT_FOUND`, `ERR_WEB_CANVAS_RECORDER_MIME_UNSUPPORTED`, `ERR_WEB_CANVAS_RECORDER_ALREADY_ACTIVE`, `ERR_WEB_CANVAS_RECORDER_INVALID_ACTION`, `ERR_WEB_CANVAS_RECORDER_START_FAILED`, `ERR_WEB_CANVAS_RECORDER_STOP_FAILED`, `ERR_WEB_CANVAS_RECORDER_ENCODE_FAILED` y `ERR_WEB_CANVAS_RECORDER_DISPOSED`. Al descartar el owner que creó el recorder se detienen la grabación y sus pistas; revoca una URL blob devuelta con `revokeBlobUrl` cuando ya no la necesites.

```tyrus
import { createCanvasRecorder, revokeBlobUrl, WebError } from "tyrus:web";

const recordCanvas = createCanvasRecorder("#preview", "video/webm");
const finishRecording = async (): Promise<void> => {
    const result = await recordCanvas("stop");
    match (result) {
        Ok(blobUrl) => { print(blobUrl); revokeBlobUrl(blobUrl); }
        Err(error) => { printError(error.code); }
    }
};
```

## Requisitos de las API del Navegador

Las capacidades del navegador tienen distintos requisitos de seguridad y permisos. Activa las API que requieren activación transitoria directamente desde un evento del usuario y gestiona la denegación o la falta de compatibilidad en la aplicación.

| Capacidad del navegador | Requisitos |
|-------------------------|------------|
| [Geolocalización](https://developer.mozilla.org/en-US/docs/Web/API/Geolocation_API) | Contexto seguro y permiso del usuario; la API no requiere activación transitoria del usuario. |
| [Cámara y micrófono](https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getUserMedia) | Contexto seguro y permiso explícito del usuario; el navegador y la Permissions Policy pueden denegar el acceso. |
| [Captura de pantalla](https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getDisplayMedia) | Contexto seguro, activación transitoria del usuario y una nueva elección del usuario para cada solicitud de captura. |
| [Escritura en el portapapeles](https://developer.mozilla.org/en-US/docs/Web/API/Clipboard/writeText) | Contexto seguro; los navegadores pueden requerir activación transitoria o permiso para el portapapeles. |
| [Notificaciones](https://developer.mozilla.org/en-US/docs/Web/API/Notifications_API) | Contexto seguro y permiso del usuario; solicita el permiso en respuesta a un gesto del usuario. |
| [Web Share](https://developer.mozilla.org/en-US/docs/Web/API/Web_Share_API) | Contexto seguro, activación transitoria del usuario y permiso en la Permissions Policy `web-share`; la compatibilidad varía según el navegador y el dispositivo. |
| [Pantalla completa](https://developer.mozilla.org/en-US/docs/Web/API/Element/requestFullscreen) | Contexto seguro, activación transitoria del usuario y permiso en la Permissions Policy `fullscreen`. |

`clipboardWriteText`, `clipboardReadText`, `copyToClipboard`, `readFromClipboard`, `copyElementText` y `clipboardWriteBlob` devuelven `Ok(value)` cuando tienen éxito y `Err(WebError)` cuando fallan. Los códigos distinguen un contexto inseguro (`ERR_WEB_CLIPBOARD_SECURE_CONTEXT`), lectura o escritura no compatible (`ERR_WEB_CLIPBOARD_READ_UNSUPPORTED`, `ERR_WEB_CLIPBOARD_WRITE_UNSUPPORTED`, `ERR_WEB_CLIPBOARD_RICH_WRITE_UNSUPPORTED`), selector no válido o sin elemento correspondiente (`ERR_WEB_CLIPBOARD_INVALID_SELECTOR`, `ERR_WEB_CLIPBOARD_ELEMENT_NOT_FOUND`), permiso denegado (`ERR_WEB_CLIPBOARD_PERMISSION_DENIED`), cancelación (`ERR_WEB_CLIPBOARD_ABORTED`) y otros fallos de lectura o escritura. Llama a estas operaciones directamente desde un gesto del usuario, como un clic, porque los navegadores pueden exigir activación transitoria. Las API requieren un contexto seguro, normalmente HTTPS o localhost.

`requestNotificationPermission` y `queryPermission` usan el mismo contrato `Promise<Result<string, WebError>>`. Un estado de permiso resuelto, como `"denied"`, es un valor `Ok`; `Err` representa una API no disponible, contexto inseguro, nombre de permiso no válido, solicitud rechazada o consulta fallida. Solicita el permiso de notificación desde un gesto del usuario. Los códigos son `ERR_WEB_NOTIFICATION_UNSUPPORTED`, `ERR_WEB_NOTIFICATION_SECURE_CONTEXT`, `ERR_WEB_NOTIFICATION_PERMISSION_DENIED`, `ERR_WEB_NOTIFICATION_REQUEST_FAILED`, `ERR_WEB_PERMISSION_QUERY_UNSUPPORTED`, `ERR_WEB_PERMISSION_SECURE_CONTEXT`, `ERR_WEB_PERMISSION_INVALID_NAME`, `ERR_WEB_PERMISSION_NAME_UNSUPPORTED` y `ERR_WEB_PERMISSION_QUERY_FAILED`.

```tyrus
import { copyToClipboard, WebError } from "tyrus:web";

const copyText = async (): Promise<void> => {
    const result = await copyToClipboard("Copied from Tyrus");
    match (result) {
        Ok(_) => print("Clipboard updated");
        Err(error) => printError(error.code);
    }
};
```

El harness de integración en el navegador se ejecutó con Google Chrome 157.0.8103.78 y valida actualizaciones del DOM mediante signals, chunks de ruta, precarga, reintentos y el inspector de desarrollo. No concede ni prueba permisos de dispositivos, portapapeles, notificaciones, uso compartido ni pantalla completa; esas capacidades y otras versiones del navegador no están cubiertas por ese resultado. Consulta la documentación vinculada de la plataforma y prueba en el navegador y dispositivo de destino antes de depender de estas capacidades.
