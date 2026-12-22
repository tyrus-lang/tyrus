---
title: ErrorBoundary
description: Catch runtime errors in component subtrees and display fallback UI in tyrus:web.
---

# ErrorBoundary

`<ErrorBoundary>` catches synchronous errors during child component rendering, reactive effects, and event handlers, plus rejected Promises returned directly by event handlers and effects and rejected Promises from `resource()` fetchers created in its child subtree. Nested boundaries isolate errors in their own subtrees. It displays fallback UI for these failures. Errors represented as `Err` values, including HTTP helper failures, remain explicit application data and do not activate the boundary.

<SignatureBlock label="Signature">&lt;ErrorBoundary fallback={fallbackNode | ((err: WebError, reset: () =&gt; void) =&gt; VNode)}&gt;{children}&lt;/ErrorBoundary&gt;</SignatureBlock>

## Usage

Pass a JSX element or a callback receiving the error and a reset function to the `fallback` prop:

```tyrus
import { ErrorBoundary, WebError } from "tyrus:web";

const ComplexWidget = () => <section>Details</section>;

export const SafeSection = () => {
    return (
        <ErrorBoundary
            fallback={(err: WebError, reset: () => void) => (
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

The boundary catches a returned rejected Promise from an event handler, but it cannot observe detached work such as a Promise the handler starts and does not return, a later timer callback, or unrelated browser callbacks. Handle those failures explicitly or report them through a returned Promise. When a failure is captured, the `fallback` view replaces the child subtree. Calling `reset` clears the error and renders the children again, recreating the failed subtree. `Err` values are not thrown and must be handled with `onfail` or `match`.

## Interface Reference

See [`ErrorBoundaryProps`](./types.md#errorboundaryprops) for full interface details.
