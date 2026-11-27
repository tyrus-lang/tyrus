```tyr
import { RouteProps } from "tyrus:web";

const route: RouteProps = { path: "/users", params: { id: "42" } };
print(route.path); // /users
```
