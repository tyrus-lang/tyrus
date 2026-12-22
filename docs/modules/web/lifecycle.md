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
import { WebDate, clearInterval, currentDate, onMount, setInterval, signal } from "tyrus:web";

export const Clock = () => {
    let [time, setTime] = signal<string>("Loading...");

    onMount(() => {
        const update = () => {
            const now = currentDate();
            setTime(`${now.hour}:${now.minute}:${now.second}`);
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

Timers created while a reactive owner is active are canceled automatically when that owner is disposed. This includes timers created inside `onMount` and `effect`; calling `clearInterval` or `clearTimeout` early also removes the timer from its owner's cleanup list, and a timeout releases its ownership as soon as it fires.

A timer belongs to the component whose code created it. When that component is removed, its pending timers are canceled and their functions never run. Updating a component in place, such as a list item kept by its key, does not cancel them. For an action that has to outlive the component that asked for it, create the timer in a component that stays on the page, and pass the function down:

<!-- @include: ../../.fragments/modules/web/lifecycle/timer-owner.md -->

DOM event handlers declared with `onClick`, `onInput`, and similar props run with the owner, error boundary, and Suspense context captured when their element was rendered. Event listeners, including `bind:value` and `bind:checked`, are removed when that owner is disposed. A queued event for an already disposed owner is ignored. Resources created synchronously by a handler, such as `deviceOrientation`, therefore follow the component lifecycle without manual cleanup.

```tyrus
import { deviceOrientation, getDeviceHeading, signal } from "tyrus:web";

const Compass = () => {
    const [heading, setHeading] = signal<f64>(getDeviceHeading());

    return (
        <button onClick={() => deviceOrientation((alpha) => setHeading(alpha))}>
            Start compass: {heading}
        </button>
    );
};
```

Disposers returned by `broadcastSubscribe`, `createIntersectionObserver`, `createResizeObserver`, `createMutationObserver`, `onShortcut`, `deviceOrientation`, `deviceMotion`, `onVisibilityChange`, `onOnlineChange`, `onClickOutside`, `onHover`, and `createInfiniteScroll` are registered with the active owner. Each disposer is idempotent and can be called early; calls made without an active owner must be disposed explicitly by the caller.

`onOnlineChange` shares one `online` listener and one `offline` listener across active subscriptions. Its callbacks run with the owner, error boundary, and Suspense context captured at subscription time, so resources created by a callback are disposed with that owner. Calling it without an active owner returns a manual disposer and keeps the subscription alive until that disposer is called.

```tyrus
import { isOnline, onOnlineChange, signal } from "tyrus:web";

const NetworkStatus = () => {
    const [online, setOnline] = signal<boolean>(isOnline());
    onOnlineChange((nextOnline: boolean): void => {
        setOnline(nextOnline);
    });

    return <p>Network: {online ? "Online" : "Offline"}</p>;
};
```

`createWebSocket` and `createWebSocketClient` close their connections when the active owner is disposed; their senders become no-ops and late callbacks are ignored. `createWorker` and `createSharedWorker` terminate or close their ports, disable senders, and ignore late messages. `createWorkerPool` terminates every worker, including busy workers, and resolves queued and active tasks with `Err(WebError)` when its owner is disposed. `runWorkerTask` terminates its worker and resolves its pending promise with `Err(WebError)` on owner disposal; `createWorkerTaskQueue` resolves queued and active tasks with `Err(WebError)` and stops dispatching. Worker tasks use `ERR_WEB_WORKER_UNSUPPORTED`, `ERR_WEB_WORKER_CREATE_FAILED`, `ERR_WEB_WORKER_TASK_FAILED`, `ERR_WEB_WORKER_RESULT_SERIALIZE`, `ERR_WEB_WORKER_POOL_UNAVAILABLE`, and `ERR_WEB_WORKER_DISPOSED`. `createBroadcastChannel` closes its channel, disables its sender, and ignores later messages. Calls made without an active owner remain the caller's responsibility.

Each function component rendered by `tyrus:web` runs under a child owner. Effects, resources, and `onCleanup` callbacks created during that component call belong to it. When a reactive branch such as `Show` replaces the component, its owner and nested effects are disposed before the replacement is rendered.

`Show` and `Switch` dispose the active branch whenever its condition changes, then create a fresh owner for the selected branch. Selecting a previously visible branch later creates new component instances and runs their mount callbacks again.

`requestAnimationFrame`, `requestIdleCallback`, `createEventSource`, `animateElement`, `createSpatialAudio`, and `createA11yAnnouncer` also bind their browser resources to the active owner. Completed frame callbacks release their cleanup records; disposal cancels pending callbacks, closes event streams and audio contexts, cancels animations, and disables announcements. The shared accessibility live region is removed only when Tyrus created it and its last owning announcer is disposed.

Messages from `createWebSocket`, `createWebSocketClient`, `createEventSource`, `createWorker`, `createSharedWorker`, `createBroadcastChannel`, `broadcastSubscribe`, and observer callbacks run with the owner, error boundary, and suspense context that created the resource. Disposed owners ignore later messages, and cleanup registered by a message callback belongs to that owner.

## onCleanup

`onCleanup` registers a disposal callback that executes when the enclosing reactive scope (such as an `effect`) re-runs or when the component unmounts.

### Signature

```tyrus
function onCleanup(fn: () => void): void
```

### Example

```tyrus
import { clearInterval, effect, onCleanup, setInterval, signal } from "tyrus:web";

export const Ticker = () => {
    const [delay, setDelay] = signal<i32>(1000);
    const [ticks, setTicks] = signal<i32>(0);

    effect(() => {
        const intervalId = setInterval(() => setTicks((previous: i32) => previous + 1), delay);

        onCleanup(() => {
            clearInterval(intervalId);
        });
    });

    return (
        <p>
            {ticks} ticks
            <button onClick={() => setDelay(250)}>Faster</button>
        </p>
    );
};
```

## Component Owner Lifetimes

Each rendered function component belongs to the owner of the DOM branch that created it. Replacing or removing a `<Show>`, `<Switch>`, or `<Dynamic>` branch disposes that branch's effects and cleanup callbacks; selecting it again creates a fresh owner and local signal state. A keyed `<For>` keeps the component owner and local signal state for an item with the same key while updating its props and index; removing the key disposes the owner. Unkeyed list positions are treated as item identity and can therefore reuse state by position.
