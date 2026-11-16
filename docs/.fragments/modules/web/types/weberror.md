```tyr
import { WebError } from "tyrus:web";

const error: WebError = {
    code: "ERR_WEB_FETCH_HTTP",
    message: "The request failed",
};
print(error.code); // ERR_WEB_FETCH_HTTP
```
