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
