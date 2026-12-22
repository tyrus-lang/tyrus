---
title: HTTP and Networking
description: Request JSON and text, open sockets and event streams, and read the connection state in tyrus:web.
---

# HTTP and Networking

These functions talk to servers and describe the connection of the visitor. The HTTP helpers return a `Result` instead of throwing, so a failed request is handled where it is made.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `fetchJson` | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Performs an HTTP GET fetch in the browser and returns parsed JSON or a structured error. |
| `postJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Performs an HTTP POST fetch with a JSON body and returns parsed JSON or a structured error. |
| `fetchText` | `(url: string, signal?: unknown) => Promise<Result<string, WebError>>` | Performs an HTTP GET request and resolves with response text or a structured request error. |
| `putJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Performs an HTTP PUT request with JSON payload. |
| `patchJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Performs an HTTP PATCH request with JSON payload. |
| `deleteJson` | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Performs an HTTP DELETE request and parses JSON response. |
| `createWebSocket` | `(url: string, onMessage: (msg: string) => void) => (data: string) => void` | Opens a WebSocket connection and returns a message sender function. |
| `createWebSocketClient` | `(url: string, onOpen: () => void, onMessage: (msg: string) => void, onClose: () => void) => (msg: string) => void` | Manages persistent bidirectional WebSocket connection with lifecycle events and message dispatcher. |
| `createEventSource` | `(url: string, onMessage: (msg: string) => void) => () => void` | Establishes a Server-Sent Events (SSE) connection and returns a close callback. |
| `sendBeaconData` | `(url: string, payload: string) => boolean` | Asynchronously transmits telemetry or analytics data to server via navigator.sendBeacon. |
| `createPeerConnection` | `(configJson: string, onIceCandidate: (c: string) => void, onTrack: (t: string) => void) => (action: string, payload?: string) => Promise<Result<string, WebError>>` | WebRTC peer connection for offers, answers, remote descriptions, ICE candidates, and close; invalid configuration, unsupported APIs, invalid actions, and negotiation failures return structured errors. |
| `isOnline` | `() => boolean` | Returns true if the browser has network connectivity. |
| `isOnlineConnection` | `() => boolean` | Returns boolean indicating whether browser currently has active internet connectivity. |
| `onOnlineChange` | `(callback: (online: boolean) => void) => () => void` | Listens to browser online/offline connectivity changes with cleanup. |
| `getNetworkInfo` | `() => NetworkInfo` | Returns network connection speed, effective type, and metrics. |
| `getNetworkType` | `() => string` | Returns active network connection type (wifi, cellular, ethernet, unknown). |
| `getConnectionEffectiveType` | `() => string` | Returns the effective network connection speed (such as 4g, 3g, 2g). |
| `getConnectionSaveData` | `() => boolean` | Checks whether the user has enabled data-saver mode on their network connection. |
| `getEffectiveBandwidth` | `() => f64` | Returns estimated network downlink speed in megabits per second (Mbps). |
| `getRoundTripTime` | `() => i32` | Returns estimated network round-trip time latency in milliseconds. |
| `createNetworkBandwidthSampler` | `(onSample: (mbps: f64) => void) => () => void` | Monitors network downlink speed changes in real-time emitting megabits per second estimates. |
| `buildUrl` | `(base: string, paramsJson: string) => string` | Formats a URL string with serialized search query parameters. |
| `createUrlSearchParams` | `(queryString: string) => (action: string, key?: string, value?: string) => string` | Manipulates URL query parameters supporting get, set, has, delete, and serialization. |
| `prefetchOnHover` | `(selector: string, url: string, delayMs?: i32) => () => void` | Predictively preloads link resources upon pointer hover intent to eliminate navigation lag. |

## Handling JSON Results

All HTTP helpers (`fetchJson`, `postJson`, `putJson`, `patchJson`, `deleteJson`, and `fetchText`) resolve with `Ok(value)` on success or `Err(WebError)` on request, HTTP status, cancellation, serialization, or body-reading failure. Handle the error with `onfail`; the generic type describes the expected JSON shape and is not runtime schema validation.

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

`WebError.code` is stable and suitable for programmatic handling. Prefixes are `FETCH`, `POST`, `PUT`, `PATCH`, `DELETE`, and `TEXT`; each method uses request, HTTP, and body-reading codes as appropriate, and methods with a body can also return `*_SERIALIZE`.
