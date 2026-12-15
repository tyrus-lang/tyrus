---
title: effect
description: Execute side effects that automatically track reactive dependencies.
---

# effect

`effect` executes a side-effect function that tracks signals read during its execution and re-runs whenever any of those signals change.

<SignatureBlock label="Signature">effect(fn: () =&gt; void | (() =&gt; void)): void</SignatureBlock>

`effect` runs synchronously on initialization to capture initial dependencies, and schedules re-runs whenever an observed signal emits a new value.

## Usage

Every rerun replaces the effect's dependency set with the signals read during that run. `onCleanup` callbacks and effects created inside the current run are disposed before the next run. Effects created under `createRoot` or `mount` are also disposed when that owner is disposed.

```tyrus
import { effect, FormEvent, signal } from "tyrus:web";

export const LoggerComponent = () => {
    let [query, setQuery] = signal<string>("tyrus");

    effect(() => {
        print(`Search query changed to: ${query}`);
    });

    return (
        <div>
            <input value={query} onInput={(e: FormEvent) => setQuery(e.target.value)} />
        </div>
    );
};
```

## Cleanup Function

An effect callback can optionally return a cleanup function. If provided, the cleanup callback is invoked immediately before the effect re-runs, and when the component unmounts:

```tyrus
effect(() => {
    const timerId = setInterval(() => {
        tick();
    }, 1000);

    return () => {
        clearInterval(timerId);
    };
});
```

This ensures timers, event listeners, websockets, or external subscriptions are disposed cleanly without memory leaks.
