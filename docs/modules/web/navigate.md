---
title: navigate
description: Programmatically trigger client-side SPA route transitions.
---

# navigate

`navigate` updates the browser location and transitions the client-side router programmatically.

<SignatureBlock label="Signature">navigate(to: string): void</SignatureBlock>

Unlike anchor links, `navigate` is invoked imperatively from event handlers, asynchronous callbacks, or form submissions.

## Usage

```tyrus
import { navigate } from "tyrus:web";

export const LoginForm = () => {
    const handleLogin = () => {
        // Perform authentication...
        navigate("/dashboard");
    };

    return (
        <form onSubmit={handleLogin}>
            <button type="submit">Sign In</button>
        </form>
    );
};
```

`navigate` pushes the new path to browser history, emits an update on the internal reactive router signal, and causes `<Routes>` to switch views without reloading the page.
