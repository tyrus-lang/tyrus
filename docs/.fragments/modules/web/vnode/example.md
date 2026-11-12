```tyrus
import { mount, VNode } from "tyrus:web";

const Header = (): VNode => {
    return (
        <header class="app-header">
            <h1>Tyrus Web</h1>
            <p>Native frontend application</p>
        </header>
    );
};

mount("#root", <Header />);
```
