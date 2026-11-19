---
title: Transitions
description: Track synchronous or asynchronous callback work and expose pending indicators in tyrus:web.
---

# Transitions

`transition` and `startTransition` expose a reactive pending indicator until their returned values settle. In a browser, they defer callback invocation by one timer task so the browser can process pending work before the callback runs. They accept synchronous results and Promises, propagate rejection to the caller, and track overlapping work independently. They do not prioritize or interrupt callback execution, and yielding does not guarantee that a frame is painted.

<SignatureBlock label="Signature">transition() -&gt; [() =&gt; boolean, (fn: () =&gt; unknown) =&gt; Promise&lt;void&gt;]&lt;br&gt;startTransition(fn: () =&gt; unknown) -&gt; Promise&lt;void&gt;</SignatureBlock>

## Usage

Use `transition` to access a pending state signal alongside a callback runner:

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

1. Calling `startTransition(fn)` or the dispatcher returned by `transition()` sets the pending accessor to `true` and schedules `fn` for the next timer task in a browser.
2. If the active owner is disposed before dispatch, the callback is skipped, the timer is cleared, and the returned Promise resolves.
3. The callback runs with its captured owner, error boundary, and Suspense boundary. Its returned value or Promise is awaited; overlapping tasks keep pending state active until all dispatched work settles.
4. Without a browser `window`, the callback runs immediately, which keeps non-browser runtime tests deterministic. Neither API prioritizes or interrupts callback work, and the browser is not guaranteed to paint before dispatch.

## API Reference

| Function | Signature | Description |
|----------|-----------|-------------|
| `transition` | `() => [() => boolean, (fn: () => unknown) => Promise<void>]` | Returns a scoped pending signal and a callback runner that tracks overlapping work. |
| `startTransition` | `(fn: () => unknown) => Promise<void>` | Yields one browser timer task before running the callback and tracks overlapping work globally; it does not prioritize or interrupt rendering. |
