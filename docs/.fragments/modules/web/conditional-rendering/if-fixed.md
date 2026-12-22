```tyrus
import { Show, signal } from "tyrus:web";

export const Loader = () => {
    const [ready, setReady] = signal(false);
    return (
        <Show when={ready} fallback={<button onClick={() => setReady(true)}>Load</button>}>
            <p>Ready</p>
        </Show>
    );
};
```
