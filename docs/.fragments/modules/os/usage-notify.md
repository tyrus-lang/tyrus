```tyrus
import { NotifyOptions, NotifyUrgency, notify } from "tyrus:os";

notify("Build complete", "All 42 tests passed.");

const options: NotifyOptions = { urgency: NotifyUrgency.Critical, timeout: 5000 };
notify("Build failed", "3 tests failed.", options);
```
