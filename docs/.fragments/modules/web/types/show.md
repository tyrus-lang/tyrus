```tyr
import { Show } from "tyrus:web";

export const Panel = () => (
    <Show when={true} fallback={<p>Loading</p>}>
        <p>Ready</p>
    </Show>
);
```
