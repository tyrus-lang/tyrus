---
title: Transitions
description: Coordinate non-blocking reactive state transitions and pending indicators in tyrus:web.
---

# Transitions

Transitions allow updating state without blocking the user interface. By deferring expensive or asynchronous view updates, `useTransition` and `startTransition` keep the application responsive while exposing a reactive pending indicator.

<SignatureBlock label="Signature">useTransition() -&gt; [() =&gt; boolean, (fn: () =&gt; void) =&gt; void]&lt;br&gt;startTransition(fn: () =&gt; void) -&gt; void</SignatureBlock>

## Usage

Use `useTransition` to access a pending state signal alongside a transition dispatcher:

```tyrus
import { useTransition, signal, Show, VNode } from "tyrus:web";

export const NavigationTabs = (): VNode => {
    let [activeTab, setActiveTab] = signal<string>("overview");
    const [isPending, startTransition] = useTransition();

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

1. Calling `startTransition(fn)` runs state updates in a deferred context.
2. The `isPending` accessor becomes `true` immediately and remains active until asynchronous promises resolve or rendering completes.
3. Once completed, `isPending` reverts to `false`, providing feedback without UI freezes.

## API Reference

| Function | Signature | Description |
|----------|-----------|-------------|
| `useTransition` | `() => [() => boolean, (fn: () => void) => void]` | Returns a scoped pending signal and transition trigger. |
| `startTransition` | `(fn: () => void) => void` | Globally marks updates inside `fn` as low-priority transitions. |
