---
title: ErrorBoundary
description: Catch runtime errors in component subtrees and display fallback UI in tyrus:web.
---

# ErrorBoundary

`<ErrorBoundary>` catches runtime exceptions and unhandled errors thrown inside child component render functions or reactive effects, displaying a fallback UI instead of crashing the application.

<SignatureBlock label="Signature">&lt;ErrorBoundary fallback={fallbackNode | ((err: WebError, reset: () =&gt; void) =&gt; VNode)}&gt;{children}&lt;/ErrorBoundary&gt;</SignatureBlock>

## Usage

Pass a JSX element or a callback receiving the error and a reset function to the `fallback` prop:

```tyrus
import { ErrorBoundary, WebError, VNode } from "tyrus:web";

export const SafeSection = (): VNode => {
    return (
        <ErrorBoundary
            fallback={(err: WebError, reset: () => void): VNode => (
                <div class="error-banner">
                    <p>Failed to render section: {err.message}</p>
                    <button class="btn btn-secondary" onClick={reset}>
                        Retry
                    </button>
                </div>
            )}
        >
            <ComplexWidget />
        </ErrorBoundary>
    );
};
```

## Error Recovery

When a recoverable exception occurs:
1. The error boundary catches the exception and isolates it from parent components.
2. The `fallback` view is rendered in place of the failing subtree.
3. Invoking the `reset` callback clears the active error state and triggers a fresh re-render of the children.

## Interface Reference

See [`ErrorBoundaryProps`](./types.md#errorboundaryprops) for full interface details.
