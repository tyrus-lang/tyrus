```tyrus
import { LocationInfo, location } from "tyrus:web";

export const Breadcrumbs = () => {
    const current: LocationInfo = location();

    return (
        <div class="breadcrumbs">
            <span>Path: {current.pathname}</span>
            <span>Search: {current.search()}</span>
            <span>Hash: {current.hash()}</span>
        </div>
    );
};
```
