```tyrus
import { Show, signal } from "tyrus:web";

export const Profile = () => {
    const [loaded, setLoaded] = signal(false);
    return (
        <Show when={loaded} fallback={<button onClick={() => setLoaded(true)}>Load profile</button>}>
            <h2>Ada Lovelace</h2>
            <p>Mathematician and writer</p>
        </Show>
    );
};
```
