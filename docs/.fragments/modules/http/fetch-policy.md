```tyrus
import { createRouter, HttpRouter } from "tyrus:http";

const app: HttpRouter = createRouter();
app.fetchPolicy({ allow: ["internal.example.com"], denyPrivate: true });
```
