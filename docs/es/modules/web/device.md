---
title: Dispositivo y Capacidades del Navegador
description: Lea la pantalla, la batería, la ubicación y el hardware, solicite permisos y use pantalla completa, compartir y notificaciones en tyrus:web.
---

# Dispositivo y Capacidades del Navegador

Estas funciones describen el dispositivo y el navegador y acceden a capacidades que requieren un permiso o un gesto del usuario.

## Funciones

| Función | Firma | Descripción |
|---------|-------|-------------|
| `getUserAgent` | `() => string` | Devuelve la identificación de user agent del navegador. |
| `getLanguage` | `() => string` | Devuelve el idioma preferido configurado en el navegador. |
| `getPreferredLanguages` | `() => string[]` | Devuelve lista de idiomas preferidos del usuario en orden de prioridad. |
| `getScreenInfo` | `() => ScreenInfo` | Devuelve las dimensiones físicas de la pantalla y la profundidad de color. |
| `getScreenOrientation` | `() => string` | Retorna el tipo de orientacion de la pantalla (por ejemplo landscape-primary). |
| `lockScreenOrientation` | `(orientation: string) => Promise<Result<boolean, WebError>>` | Bloquea la orientación de pantalla o devuelve un error estructurado para APIs no compatibles, contextos inseguros, orientaciones no válidas o contextos de navegación no aptos. |
| `unlockScreenOrientation` | `() => void` | Libera bloqueos de orientacion de la pantalla. |
| `createScreenOrientationLock` | `(orientation: string) => Promise<Result<boolean, WebError>>` | Bloquea la orientación de pantalla en vertical u horizontal o devuelve un error estructurado del navegador. |
| `unlockScreenOrientationLock` | `() => void` | Desbloquea orientacion de pantalla devolviendo el control a la rotacion automatica del sistema. |
| `getDevicePixelRatio` | `() => f64` | Devuelve el multiplicador de resolucion de relacion de pixeles del dispositivo. |
| `getDisplayRefreshRate` | `() => Promise<i32>` | Mide la frecuencia de actualización de la pantalla en hercios mediante muestreo de fotogramas y devuelve `60` cuando el navegador no proporciona `requestAnimationFrame`. |
| `isHdrSupported` | `() => boolean` | Comprueba si la pantalla actual soporta contenido de alto rango dinamico (HDR). |
| `isFoldableDevice` | `() => boolean` | Detecta dispositivos de pantalla dual y plegables mediante media queries CSS screen-spanning. |
| `isTouchDevice` | `() => boolean` | Detecta si el hardware del dispositivo admite interacciones tactiles. |
| `isTouchScreenDevice` | `() => boolean` | Detecta si el dispositivo cuenta con hardware de entrada tactil via navigator.maxTouchPoints. |
| `getHardwareConcurrency` | `() => i32` | Retorna el numero de nucleos logicos del procesador disponibles en el navegador. |
| `getDeviceCpuCores` | `() => i32` | Devuelve el número de procesadores lógicos de `navigator.hardwareConcurrency` o `0` cuando el valor no está disponible. |
| `getDeviceMemory` | `() => f64` | Retorna la cantidad aproximada de memoria RAM en gigabytes. |
| `getMemoryUsageInfo` | `() => string` | Devuelve metricas de heap JS (usado, total y limite de heap) en cadena JSON. |
| `getBattery` | `() => Promise<Result<BatteryInfo, WebError>>` | Devuelve el estado de la batería o un error estructurado de compatibilidad/lectura. |
| `getBatteryStatus` | `() => Promise<Result<string, WebError>>` | Devuelve el estado de la batería como JSON o un error estructurado de compatibilidad o lectura. |
| `isLowPowerMode` | `() => boolean` | Usa la preferencia de movimiento reducido como indicación; no detecta batería ni el modo de energía del sistema operativo. |
| `getCurrentPosition` | `() => Promise<Result<GeoPosition, WebError>>` | Obtiene la posición geográfica actual o devuelve un error estructurado del navegador. |
| `watchPosition` | `(callback: (pos: GeoPosition) => void) => i32` | Monitorea continuamente la posicion geografica del dispositivo. |
| `clearWatch` | `(watchId: i32) => void` | Cancela el monitoreo de posicion geografica. |
| `isGeolocationSupported` | `() => boolean` | Comprueba si los sensores de posicionamiento geografico del dispositivo estan disponibles. |
| `calculateGeoDistance` | `(lat1: f64, lon1: f64, lat2: f64, lon2: f64) => f64` | Calcula distancia geodesica entre dos coordenadas en metros mediante la formula de Haversine. |
| `getDeviceHeading` | `() => f64` | Devuelve el rumbo magnético más reciente de la brújula en grados de 0.0 a 360.0. Al llamarse bajo un owner activo, comparte un listener de orientación y lo elimina al descartar el último owner; fuera de un owner, devuelve la lectura actual sin suscribirse al evento. |
| `deviceOrientation` | `(callback: (alpha: f64, beta: f64, gamma: f64) => void) => () => void` | Escucha cambios en la orientacion del dispositivo con limpieza automatica. |
| `deviceMotion` | `(callback: (accelX: f64, accelY: f64, accelZ: f64) => void) => () => void` | Escucha telemetria de aceleracion del dispositivo. |
| `vibrate` | `(durationMs: i32) => boolean` | Hace vibrar el dispositivo si el hardware lo soporta. |
| `vibrateDevicePattern` | `(patternCsv: string) => boolean` | Dispara patron complejo de pulsos de vibracion en dispositivos moviles compatibles. |
| `requestFullscreen` | `() => Promise<Result<void, WebError>>` | Solicita el modo de pantalla completa e informa de API no compatible, contexto inseguro, cancelación o fallos del navegador. |
| `exitFullscreen` | `() => Promise<Result<void, WebError>>` | Sale del modo de pantalla completa e informa de API no compatible o fallos del navegador. |
| `isFullscreen` | `() => boolean` | Devuelve true si el documento está actualmente en modo de pantalla completa. |
| `requestPointerLock` | `(selector: string) => Promise<Result<boolean, WebError>>` | Solicita el bloqueo de captura del puntero; las API no compatibles, los selectores no válidos, los elementos ausentes o la falta de activación del usuario devuelven errores estructurados. |
| `exitPointerLock` | `() => void` | Libera el bloqueo de captura de puntero activo. |
| `isPointerLocked` | `() => boolean` | Comprueba si el bloqueo de puntero esta activo en algun elemento. |
| `createPointerLock` | `(selector: string, onMove: (dx: f64, dy: f64) => void) => () => void` | Bloquea cursor del raton dentro de elemento para movimiento 3D y control preciso de canvas. |
| `isPointerLockActive` | `() => boolean` | Comprueba si el bloqueo de cursor del raton se encuentra activo en algun elemento. |
| `getGamepadCount` | `() => i32` | Devuelve el recuento de gamepads de hardware conectados actualmente. |
| `createGamepad` | `(gamepadIndex?: i32) => () => string` | Consulta posiciones de ejes y botones de gamepad conectado como cadena JSON. |
| `requestWakeLock` | `() => Promise<Result<boolean, WebError>>` | Solicita un bloqueo de pantalla e informa de fallos de compatibilidad, contexto inseguro, permiso o cancelación. |
| `releaseWakeLock` | `() => Promise<Result<void, WebError>>` | Libera un bloqueo de pantalla activo e informa de errores de liberación. |
| `keepScreenAwake` | `(enable: boolean) => Promise<Result<boolean, WebError>>` | Solicita o libera Screen Wake Lock; API no compatible, contexto no seguro y errores de solicitud o liberación devuelven errores estructurados. |
| `isScreenWakeLockSupported` | `() => boolean` | Comprueba si la API Screen Wake Lock esta soportada por el sistema operativo y navegador. |
| `queryPermission` | `(name: string) => Promise<Result<string, WebError>>` | Consulta un permiso del navegador y distingue el estado del permiso de las API no disponibles y los fallos de consulta. |
| `requestNotificationPermission` | `() => Promise<Result<string, WebError>>` | Solicita permiso al usuario para mostrar notificaciones del sistema e informa de fallos del navegador con códigos estables. |
| `showNotification` | `(title: string, body: string) => void` | Muestra una notificación nativa del sistema operativo. |
| `createSystemNotification` | `(title: string, body?: string, iconUrl?: string) => Promise<Result<boolean, WebError>>` | Muestra una notificación; permiso denegado, API no compatible, título no válido y errores del navegador devuelven errores estructurados. |
| `isNotificationsSupported` | `() => boolean` | Comprueba si las notificaciones push de escritorio y moviles son compatibles. |
| `setAppBadge` | `(count: i32) => Promise<Result<void, WebError>>` | Establece el indicador del icono de la aplicación o devuelve errores estructurados de compatibilidad, seguridad y navegador. |
| `clearAppBadge` | `() => Promise<Result<void, WebError>>` | Borra el indicador del icono de la aplicación o devuelve errores estructurados de compatibilidad, seguridad y navegador. |
| `share` | `(title: string, text: string, url: string) => Promise<Result<void, WebError>>` | Abre el uso compartido nativo y devuelve errores estructurados de compatibilidad, contexto inseguro, cancelación, permiso o navegador. |
| `canShare` | `() => boolean` | Devuelve true si el dispositivo soporta compartir contenidos de forma nativa. |
| `createWebShareTarget` | `(title: string, text?: string, url?: string) => Promise<Result<boolean, WebError>>` | Abre el panel nativo para compartir; API no compatible, cancelación del usuario y errores del navegador devuelven errores estructurados. |
| `isWebShareSupported` | `() => boolean` | Comprueba si la Web Share API nativa esta disponible en el entorno de ejecucion actual. |
| `registerServiceWorker` | `(scriptUrl: string) => Promise<Result<void, WebError>>` | Registra un Service Worker o devuelve un error estructurado del navegador; el funcionamiento sin conexión depende de la implementación del worker. |
| `unregisterServiceWorker` | `() => Promise<Result<boolean, WebError>>` | Elimina el registro del Service Worker e informa de fallos de consulta o eliminación. |
| `isServiceWorkerSupported` | `() => boolean` | Comprueba si los Service Workers en segundo plano y las funciones PWA estan disponibles. |
| `isWebGlSupported` | `() => boolean` | Comprueba si el entorno del navegador admite renderizado WebGL por hardware. |
| `isWebGpuSupported` | `() => boolean` | Comprueba si el motor del navegador admite graficos WebGPU de ultima generacion. |
| `isWasmSupported` | `() => boolean` | Comprueba si la ejecucion de WebAssembly es compatible de forma nativa. |
| `isWebAudioSupported` | `() => boolean` | Comprueba si el contexto de la API Web Audio es compatible. |
| `isPictureInPictureSupported` | `() => boolean` | Comprueba si el modo Picture-in-Picture de video esta habilitado por el navegador. |
| `isPictureInPictureActive` | `() => boolean` | Comprueba si algun elemento de video se esta reproduciendo en Picture-in-Picture. |
| `createEyeDropperPicker` | `() => Promise<Result<string, WebError>>` | Abre la herramienta EyeDropper del navegador y devuelve un color o un error estructurado de compatibilidad, contexto, cancelación u operación. |
| `isEyeDropperAvailable` | `() => boolean` | Comprueba si la API EyeDropper de captura de color en pantalla esta soportada nativamente. |

Los utilitarios de metadatos devuelven valores de las API disponibles en el navegador. Cuando una API no existe, dimensiones de pantalla, memoria, núcleos de CPU y métricas de red desconocidos usan cero; el tipo de red usa `unknown`; user agent e idioma usan una cadena vacía; y la lista de idiomas usa una lista vacía. Conectividad, visibilidad y foco del documento devuelven `false`. `isLowPowerMode` usa actualmente la preferencia de movimiento reducido como indicación y no detecta batería ni el modo de energía del sistema operativo. `isWasmSupported` consulta el soporte de WebAssembly del runtime JavaScript.

## Resultados estructurados de operaciones del navegador

`getCurrentPosition`, `getBattery`, `requestWakeLock`, `releaseWakeLock`, `registerServiceWorker` y `unregisterServiceWorker` se resuelven con `Ok(value)` cuando tienen éxito y `Err(WebError)` cuando fallan; los errores recuperables no rechazan estas Promises. `WebError.code` es estable para la lógica del programa: geolocalización usa `ERR_WEB_GEOLOCATION_UNSUPPORTED`, `ERR_WEB_GEOLOCATION_SECURE_CONTEXT`, `ERR_WEB_GEOLOCATION_PERMISSION_DENIED`, `ERR_WEB_GEOLOCATION_TIMEOUT` y `ERR_WEB_GEOLOCATION_FAILED`; batería usa `ERR_WEB_BATTERY_UNSUPPORTED` y `ERR_WEB_BATTERY_READ_FAILED`; Wake Lock usa `ERR_WEB_WAKE_LOCK_UNSUPPORTED`, `ERR_WEB_WAKE_LOCK_SECURE_CONTEXT`, `ERR_WEB_WAKE_LOCK_REQUEST_FAILED`, `ERR_WEB_WAKE_LOCK_ABORTED` y `ERR_WEB_WAKE_LOCK_RELEASE_FAILED`; Service Worker usa `ERR_WEB_SERVICE_WORKER_UNSUPPORTED`, `ERR_WEB_SERVICE_WORKER_SECURE_CONTEXT`, `ERR_WEB_SERVICE_WORKER_REGISTER_FAILED` y `ERR_WEB_SERVICE_WORKER_UNREGISTER_FAILED`. El helper JSON heredado `getBatteryStatus` también devuelve `Result<string, WebError>`; su cadena JSON de éxito usa los mismos códigos de error de batería. Pantalla completa usa `ERR_WEB_FULLSCREEN_UNSUPPORTED`, `ERR_WEB_FULLSCREEN_SECURE_CONTEXT`, `ERR_WEB_FULLSCREEN_ABORTED`, `ERR_WEB_FULLSCREEN_REQUEST_FAILED` y `ERR_WEB_FULLSCREEN_EXIT_FAILED`. El uso compartido utiliza `ERR_WEB_SHARE_UNSUPPORTED`, `ERR_WEB_SHARE_SECURE_CONTEXT`, `ERR_WEB_SHARE_ABORTED`, `ERR_WEB_SHARE_PERMISSION_DENIED` y `ERR_WEB_SHARE_FAILED`; los indicadores de aplicación utilizan `ERR_WEB_BADGE_UNSUPPORTED`, `ERR_WEB_BADGE_SECURE_CONTEXT`, `ERR_WEB_BADGE_SET_FAILED` y `ERR_WEB_BADGE_CLEAR_FAILED`. Cache Storage usa `ERR_WEB_CACHE_UNSUPPORTED`, `ERR_WEB_CACHE_SECURE_CONTEXT`, `ERR_WEB_CACHE_PUT_FAILED`, `ERR_WEB_CACHE_MATCH_FAILED` y `ERR_WEB_CACHE_DELETE_FAILED`. EyeDropper usa `ERR_WEB_EYEDROPPER_UNSUPPORTED`, `ERR_WEB_EYEDROPPER_SECURE_CONTEXT`, `ERR_WEB_EYEDROPPER_ABORTED` y `ERR_WEB_EYEDROPPER_FAILED`; la captura de pantalla usa `ERR_WEB_SCREENSHOT_UNSUPPORTED`, `ERR_WEB_SCREENSHOT_INVALID_SELECTOR`, `ERR_WEB_SCREENSHOT_TARGET_NOT_FOUND`, `ERR_WEB_SCREENSHOT_CANVAS_UNAVAILABLE`, `ERR_WEB_SCREENSHOT_DIMENSIONS_INVALID` y `ERR_WEB_SCREENSHOT_RENDER_FAILED`.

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

`requestNotificationPermission` y `queryPermission` usan el mismo contrato `Promise<Result<string, WebError>>`. Un estado de permiso resuelto, como `"denied"`, es un valor `Ok`; `Err` representa una API no disponible, contexto inseguro, nombre de permiso no válido, solicitud rechazada o consulta fallida. Solicita el permiso de notificación desde un gesto del usuario. Los códigos son `ERR_WEB_NOTIFICATION_UNSUPPORTED`, `ERR_WEB_NOTIFICATION_SECURE_CONTEXT`, `ERR_WEB_NOTIFICATION_PERMISSION_DENIED`, `ERR_WEB_NOTIFICATION_REQUEST_FAILED`, `ERR_WEB_PERMISSION_QUERY_UNSUPPORTED`, `ERR_WEB_PERMISSION_SECURE_CONTEXT`, `ERR_WEB_PERMISSION_INVALID_NAME`, `ERR_WEB_PERMISSION_NAME_UNSUPPORTED` y `ERR_WEB_PERMISSION_QUERY_FAILED`.

El harness de integración en el navegador se ejecutó con Google Chrome 157.0.8103.78 y valida actualizaciones del DOM mediante signals, chunks de ruta, precarga, reintentos y el inspector de desarrollo. No concede ni prueba permisos de dispositivos, portapapeles, notificaciones, uso compartido ni pantalla completa; esas capacidades y otras versiones del navegador no están cubiertas por ese resultado. Consulta la documentación vinculada de la plataforma y prueba en el navegador y dispositivo de destino antes de depender de estas capacidades.
