```tyrus
import { params } from "tyrus:web";

export const ItemDetail = () => {
    const routeParams = params();

    return (
        <div>
            <h2>Item ID: {routeParams["id"] ?? "unknown"}</h2>
        </div>
    );
};
```
