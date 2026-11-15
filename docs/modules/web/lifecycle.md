---
title: Lifecycle (onMount & onCleanup)
description: Register lifecycle callbacks and reactive cleanup handlers in tyrus:web.
---

# onMount & onCleanup

`tyrus:web` provides lifecycle primitives designed for fine-grained reactive applications: `onMount` executes once after a component is attached to the DOM, and `onCleanup` runs when a reactive computation re-evaluates or when a component is disposed.

## onMount

`onMount` schedules a callback to run once after the component has mounted in the browser. It is ideal for initializing WebGL/Canvas contexts, setting up browser event listeners, or kicking off initial async data loads.

### Signature

```tyrus
function onMount<T>(fn: () => T): void
```

The callback can be synchronous or `async () => Promise<void>`. If it returns a function, that return function is automatically registered as a cleanup callback.

### Example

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

## onCleanup

`onCleanup` registers a disposal callback that executes when the enclosing reactive scope (such as an `effect`) re-runs or when the component unmounts.

### Signature

```tyrus
function onCleanup(fn: () => void): void
```

### Example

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

## Timers and Utilities

`tyrus:web` exports browser timers and page utilities directly:

| Function | Signature | Description |
|----------|-----------|-------------|
| `setInterval` | `(fn: () => void, ms: i32) => i32` | Repeatedly calls a function with a fixed time delay between each call. |
| `clearInterval` | `(id: i32) => void` | Cancels a timed, repeating action previously established by `setInterval`. |
| `setTimeout` | `(fn: () => void, ms: i32) => i32` | Sets a timer which executes a function once after the timer expires. |
| `clearTimeout` | `(id: i32) => void` | Cancels a timeout previously established by `setTimeout`. |
| `setTitle` | `(title: string) => void` | Updates the browser document title (`document.title`). |
| `setMeta` | `(name: string, content: string) => void` | Sets or updates a `<meta>` element in the document `<head>`. |
| `getStorageItem` | `(key: string) => string?` | Reads an entry from browser `localStorage`. |
| `setStorageItem` | `(key: string, value: string) => void` | Writes an entry to browser `localStorage`. |
| `removeStorageItem` | `(key: string) => void` | Removes an entry from browser `localStorage`. |
| `clearStorage` | `() => void` | Clears all entries from browser `localStorage`. |
| `getSessionItem` | `(key: string) => string?` | Reads an entry from browser `sessionStorage`. |
| `setSessionItem` | `(key: string, value: string) => void` | Writes an entry to browser `sessionStorage`. |
| `removeSessionItem` | `(key: string) => void` | Removes an entry from browser `sessionStorage`. |
| `clearSession` | `() => void` | Clears all entries from browser `sessionStorage`. |
| `getCookie` | `(name: string) => string?` | Reads a cookie value by name from `document.cookie`. |
| `setCookie` | `(name: string, value: string) => void` | Writes a cookie to `document.cookie`. |
| `removeCookie` | `(name: string) => void` | Deletes a cookie by setting its expiration in the past. |
| `clipboardWriteText` | `(text: string) => Promise<void>` | Writes text asynchronously to the system clipboard. |
| `clipboardReadText` | `() => Promise<string>` | Reads text asynchronously from the system clipboard. |
| `requestAnimationFrame` | `(fn: () => void) => i32` | Enqueues a callback before the next browser repaint. |
| `cancelAnimationFrame` | `(id: i32) => void` | Cancels an animation frame request previously scheduled. |
| `performanceNow` | `() => f64` | Returns a high-resolution timestamp in milliseconds. |
| `scrollTo` | `(x: i32, y: i32) => void` | Scrolls the window to a particular set of coordinates. |
| `scrollBy` | `(x: i32, y: i32) => void` | Scrolls the document in the window by the given amount. |
| `isOnline` | `() => boolean` | Returns true if the browser has network connectivity. |
| `vibrate` | `(durationMs: i32) => boolean` | Pulses the vibration hardware on the device if supported. |
