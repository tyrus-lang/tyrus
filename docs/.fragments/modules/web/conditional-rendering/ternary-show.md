```tyrus
import { Show, signal } from "tyrus:web";

export const Greeting = () => {
    const [signedIn, setSignedIn] = signal(false);
    return (
        <Show when={signedIn} fallback={<button onClick={() => setSignedIn(true)}>Sign in</button>}>
            <button onClick={() => setSignedIn(false)}>Sign out</button>
        </Show>
    );
};
```
