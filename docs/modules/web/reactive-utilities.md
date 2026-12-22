---
title: Reactive Utilities
description: Batch and untrack reads, create owners, watch values, keep history and snapshots of signals, and build state machines and stores in tyrus:web.
---

# Reactive Utilities

These functions build on [`signal`](./signal.md), [`computed`](./computed.md), and [`effect`](./effect.md). `createSignal`, `createMemo`, and `createEffect` are other names for those three.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `batch` | `<T>(fn: () => T) => T` | Suppresses intermediate notifications and commits state changes at once. |
| `untrack` | `<T>(fn: () => T) => T` | Evaluates a function without registering dependencies in the calling reactive scope. |
| `createRoot` | `<T>(fn: (dispose: () => void, registerCleanup: (cleanup: () => void) => void) => T) => T` | Runs an isolated computation root with disposal and owner-bound cleanup registration. |
| `setSignalValue` | `<T>(setter: (value: T) => void, value: T) => void` | Stores a value directly when it is a function, bypassing updater interpretation. |
| `createSignal` | `<T>(initial: T) => [Signal<T>, (value: T \| ((current: T) => T)) => void]` | Canonical alias for signal state constructor. |
| `createMemo` | `<T>(fn: () => T) => Signal<T>` | Canonical alias for computed derived signal. |
| `createEffect` | `(fn: () => void \| (() => void)) => void` | Canonical alias for effect reactive runner. |
| `watch` | `<T>(accessor: () => T, callback: (current: T, prev: T) => void) => () => void` | Observes a reactive computation and fires a callback with previous and current values. |
| `createPrevious` | `<T>(accessor: () => T) => () => T?` | Creates a reactive accessor returning the previous value of a signal or computation. |
| `createSignalHistory` | `<T>(initial: T, capacity?: i32) => [T, (val: T) => void, () => void, () => void, () => boolean, () => boolean]` | Provides native time-travel state tracking with undo and redo for signals. |
| `serializeSignalSnapshot` | `() => string` | Serializes state of all registered reactive signals into portable JSON string. |
| `restoreSignalSnapshot` | `(snapshotJson: string) => void` | Restores values of registered reactive signals from previous JSON snapshot atomically. |
| `createMachine` | `(configJson: string) => (event: string) => string` | Creates a declarative finite-state machine with signals and transitions. |
| `createSyncedStore` | `(key: string, initialJson: string, onSync: (data: string) => void) => (data: string) => void` | Initializes from the stored value or `initialJson`, then synchronizes updates through BroadcastChannel with the `storage` event as a fallback; owned listeners and channels are released on disposal. |
| `createContext` | `<T>(defaultValue: T) => [() => T, (value: T) => void]` | Creates a reactive value getter and setter backed by a signal. It does not provide tree-scoped providers or consumers. |
| `createStore` | `<T>(initialValue: T) => [T, (value: T) => void]` | Creates a reactive proxy for an object or array. Nested reads are tracked, and nested mutations notify active computations; the setter applies a shallow update. |

## Reactive Context and Stores

`createContext` returns a reactive getter and setter for one value. It behaves like a signal pair and does not create a provider/consumer tree. `createStore` accepts a plain object or array and returns a deeply wrapped proxy plus a shallow value updater; nested values that are not plain objects or arrays remain unproxied. Reads inside an active computation subscribe to the store, so assignments and deletions at any nesting level notify that computation. Store tracking currently uses one shared version per store, so a mutation can rerun computations that read unrelated properties of the same store.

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
