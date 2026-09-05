```tyrus
import { createRouter, HttpError, HttpRouter } from "tyrus:http";

const app: HttpRouter = createRouter();

try {
    app.listen(3000);
} catch (error: HttpError) {
    console.error(`${error.code}: ${error.message}`);
}
```
