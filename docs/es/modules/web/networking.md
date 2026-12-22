---
title: HTTP y Red
description: Solicite JSON y texto, abra sockets y flujos de eventos y lea el estado de la conexión en tyrus:web.
---

# HTTP y Red

Estas funciones hablan con servidores y describen la conexión del visitante. Los auxiliares HTTP devuelven un `Result` en lugar de lanzar, de modo que una solicitud fallida se maneja donde se hace.

## Funciones

| Función | Firma | Descripción |
|---------|-------|-------------|
| `fetchJson` | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Realiza una solicitud HTTP GET en el navegador y devuelve el JSON analizado o un error estructurado. |
| `postJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Realiza una solicitud HTTP POST con cuerpo JSON y devuelve el JSON analizado o un error estructurado. |
| `fetchText` | `(url: string, signal?: unknown) => Promise<Result<string, WebError>>` | Ejecuta solicitud HTTP GET y devuelve el texto o un error estructurado. |
| `putJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Ejecuta solicitud HTTP PUT con carga JSON. |
| `patchJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Ejecuta solicitud HTTP PATCH con carga JSON. |
| `deleteJson` | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Ejecuta solicitud HTTP DELETE y analiza la respuesta JSON. |
| `createWebSocket` | `(url: string, onMessage: (msg: string) => void) => (data: string) => void` | Abre una conexion WebSocket y devuelve una funcion emisora de mensajes. |
| `createWebSocketClient` | `(url: string, onOpen: () => void, onMessage: (msg: string) => void, onClose: () => void) => (msg: string) => void` | Gestiona conexion bidireccional WebSocket persistente con eventos de ciclo de vida y emision. |
| `createEventSource` | `(url: string, onMessage: (msg: string) => void) => () => void` | Establece conexion Server-Sent Events (SSE) y devuelve callback de cierre. |
| `sendBeaconData` | `(url: string, payload: string) => boolean` | Transmite telemetria y analitica de forma asincrona y confiable mediante navigator.sendBeacon. |
| `createPeerConnection` | `(configJson: string, onIceCandidate: (c: string) => void, onTrack: (t: string) => void) => (action: string, payload?: string) => Promise<Result<string, WebError>>` | Conexión WebRTC para ofertas, respuestas, descripciones remotas, candidatos ICE y cierre; configuración no válida, API no compatible, acción no válida y errores de negociación devuelven errores estructurados. |
| `isOnline` | `() => boolean` | Devuelve true si el navegador tiene conectividad de red. |
| `isOnlineConnection` | `() => boolean` | Devuelve booleano indicando si el navegador tiene conectividad activa a internet. |
| `onOnlineChange` | `(callback: (online: boolean) => void) => () => void` | Escucha cambios de conectividad de red con descarte automatico. |
| `getNetworkInfo` | `() => NetworkInfo` | Devuelve velocidad de conexión, tipo efectivo y métricas de red. |
| `getNetworkType` | `() => string` | Devuelve el tipo de conexion de red activa (wifi, cellular, ethernet, unknown). |
| `getConnectionEffectiveType` | `() => string` | Devuelve la velocidad efectiva de la conexion de red (como 4g, 3g, 2g). |
| `getConnectionSaveData` | `() => boolean` | Comprueba si el usuario ha habilitado el modo de ahorro de datos en su conexion. |
| `getEffectiveBandwidth` | `() => f64` | Devuelve velocidad estimada de bajada de la red en megabits por segundo (Mbps). |
| `getRoundTripTime` | `() => i32` | Devuelve tiempo estimado de ida y vuelta (RTT) de latencia de red en milisegundos. |
| `createNetworkBandwidthSampler` | `(onSample: (mbps: f64) => void) => () => void` | Monitoriza cambios en velocidad de bajada de red emitiendo estimaciones en megabits por segundo. |
| `buildUrl` | `(base: string, paramsJson: string) => string` | Da formato a una cadena de URL con parametros de busqueda serializados. |
| `createUrlSearchParams` | `(queryString: string) => (action: string, key?: string, value?: string) => string` | Modifica parametros de consulta URL admitiendo get, set, has, delete y serializacion. |
| `prefetchOnHover` | `(selector: string, url: string, delayMs?: i32) => () => void` | Precarga predictivamente recursos de enlaces al pasar el raton para anular latencia. |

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
