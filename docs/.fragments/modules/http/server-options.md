```tyrus
import { createRouter, HttpRouter, ServerOptions } from "tyrus:http";

const app: HttpRouter = createRouter();

app.listen(3000, {
    host: "127.0.0.1",
    requestTimeout: "30s",
    maxConcurrentRequests: 1024,
});
```
