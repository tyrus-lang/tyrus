---
title: signal
description: Create fine-grained reactive state in tyrus:web.
---

# signal

`signal` creates a fine-grained reactive state container initialized with a given value.

<SignatureBlock label="Signature">signal&lt;T&gt;(initial: T): [Signal&lt;T&gt;, (value: T) =&gt; void]</SignatureBlock>

The function returns a tuple containing:
1. The current value, typed `Signal<T>`: read it by name, with no call. Reading it inside JSX or an `effect` registers that reader as an active subscriber.
2. A setter function `(value: T) => void`: calling it updates the internal value and automatically notifies all subscribers to re-run.

## Usage

Destructure the returned tuple with `const` or `let`:

```tyrus
import { signal } from "tyrus:web";

export const Counter = () => {
    let [count, setCount] = signal<i32>(0);

    return (
        <div class="counter">
            <p>Current count: {count}</p>
            <button onClick={() => setCount(count + 1)}>Increment</button>
        </div>
    );
};
```

## Reactive Lowering

When a signal is read inside JSX interpolation (`{count}`) or dynamic element attributes (`class={count > 0 ? "positive" : ""}`), the Tyrus compiler lowers the expression into a surgical DOM subscription.

Unlike virtual DOM diffing engines that re-render entire component subtrees, signals trigger updates exclusively on the specific text node or DOM attribute that read the signal.

## Signals in Props and Functions

A prop read inside JSX or an attribute follows the signal it was given, and so does a call to a function that reads a signal. A value stored in a `const` while the component runs is read once and stays as it was:

<!-- @include: ../../.fragments/modules/web/signal/props.md -->

## Functional Setter Updates

The setter also accepts a transformer function that receives the previous value and returns the next value:

```tyrus
setCount((prev: i32) => prev + 1);
```

## Storing Function Values

A setter treats a function argument as an updater. Use `setSignalValue` when the function itself is the value to store:

```tyrus
import { setSignalValue, signal } from "tyrus:web";

let [callback, setCallback] = signal<() => string>(() => "initial");
setSignalValue(setCallback, () => "stored");
```

## untrack

The `untrack` helper executes a callback without registering any signal reads as reactive dependencies:

```tyrus
import { effect, signal, untrack } from "tyrus:web";

let [count, setCount] = signal<i32>(0);
let [logging, setLogging] = signal<boolean>(true);

effect((): void => {
    const isLoggingEnabled: boolean = untrack((): boolean => logging);
    if (isLoggingEnabled) {
        print("Count: " + String(count));
    }
});
```

## createRoot

Creates an isolated reactive computation root that is not tracked by any parent effect. The callback receives a disposer and a root-bound cleanup registrar. The registrar remains safe to use after `await` and executes cleanup immediately if the root has already been disposed:

```tyrus
import { createRoot, effect, signal } from "tyrus:web";

type CleanupRegistrar = (cleanup: () => void) => void;

const initializeRoot = (disposeRoot: () => void, registerCleanup: CleanupRegistrar): (() => void) => {
    let [count, setCount] = signal<i32>(0);
    effect((): void => {
        print("Root count: " + String(count));
    });
    registerCleanup((): void => print("Root resource released"));
    return disposeRoot;
};
const dispose = createRoot(initializeRoot);

// Dispose all reactive computations inside the root:
dispose();
```
