```tyr
import { ErrorBoundary } from "tyrus:web";

const Panel = () => <p>Panel content</p>;

export const SafePanel = () => (
    <ErrorBoundary fallback={<p>Could not load panel</p>}>
        <Panel />
    </ErrorBoundary>
);
```
