---
title: Transitions
description: Coordinate non-blocking reactive state transitions and pending indicators in tyrus:web.
---

# Transitions

`transition` and `startTransition` run callbacks immediately and expose a reactive pending indicator. The JavaScript runtime tracks a returned thenable, but the typed Tyrus API currently accepts only synchronous callbacks. These functions do not defer, prioritize, interrupt, or schedule rendering.

<SignatureBlock label="Signature">transition() -&gt; [() =&gt; boolean, (fn: () =&gt; void) =&gt; void]&lt;br&gt;startTransition(fn: () =&gt; void) -&gt; void</SignatureBlock>

## Usage

Use `transition` to access a pending state signal alongside a transition dispatcher:

```tyrus
import { transition, signal, Show } from "tyrus:web";

export const NavigationTabs = () => {
    let [activeTab, setActiveTab] = signal<string>("overview");
    const [isPending, startTransition] = transition();

    const switchTab = (nextTab: string): void => {
        startTransition((): void => {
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
2. The pending accessor becomes `true` until the returned value or thenable settles; overlapping tasks keep it true until all tasks settle.
3. Synchronous callbacks execute immediately and clear the pending state in a microtask, so the indicator may be too brief to paint. The current Tyrus API types callbacks as synchronous; async callback tracking is not yet part of its typed public contract. This API does not schedule rendering.

## API Reference

| Function | Signature | Description |
|----------|-----------|-------------|
| `transition` | `() => [() => boolean, (fn: () => void) => void]` | Returns a scoped pending signal and a callback runner that tracks synchronous callback execution. |
| `startTransition` | `(fn: () => void) => void` | Tracks callback execution in a global pending signal; it does not schedule rendering. |
