---
title: Transitions
description: Coordinate non-blocking reactive state transitions and pending indicators in tyrus:web.
---

# Transitions

`transition` and `startTransition` run callbacks immediately and expose a reactive pending indicator until their returned values settle. They accept synchronous results and Promises, propagate rejection to the caller, and track overlapping work independently. They do not defer, prioritize, interrupt, or schedule rendering.

<SignatureBlock label="Signature">transition() -&gt; [() =&gt; boolean, (fn: () =&gt; unknown) =&gt; Promise&lt;void&gt;]&lt;br&gt;startTransition(fn: () =&gt; unknown) -&gt; Promise&lt;void&gt;</SignatureBlock>

## Usage

Use `transition` to access a pending state signal alongside a transition dispatcher:

```tyrus
import { transition, signal, Show } from "tyrus:web";

export const NavigationTabs = () => {
    let [activeTab, setActiveTab] = signal<string>("overview");
    const [isPending, startTransition] = transition();

    const switchTab = (nextTab: string): Promise<void> => {
        return startTransition((): void => {
            setActiveTab(nextTab);
        });
    };

    return (
        <div class="tabs-container">
            <nav class="tab-bar">
                <button
                    class="tab-button"
                    onClick={() => switchTab("overview")}
                >
                    Overview
                </button>
                <button
                    class="tab-button"
                    onClick={() => switchTab("reports")}
                >
                    Reports
                </button>
            </nav>

            <Show when={isPending()}>
                <span class="transition-spinner">Updating view...</span>
            </Show>

            <section class="tab-content">
                <p>Current Tab: {activeTab}</p>
            </section>
        </div>
    );
};
```

## How It Works

1. Calling `startTransition(fn)` or the dispatcher returned by `transition()` invokes `fn` immediately.
2. The pending accessor becomes `true` until each returned value or Promise settles; overlapping tasks keep it true until all tasks settle.
3. Both APIs return `Promise<void>` and propagate callback rejections. Synchronous callbacks still settle asynchronously through Promise normalization, so their pending indicator may be too brief to paint. This API tracks work but does not schedule rendering.

## API Reference

| Function | Signature | Description |
|----------|-----------|-------------|
| `transition` | `() => [() => boolean, (fn: () => unknown) => Promise<void>]` | Returns a scoped pending signal and a callback runner that tracks overlapping work. |
| `startTransition` | `(fn: () => unknown) => Promise<void>` | Tracks callback execution in a global pending signal; it does not schedule rendering. |
