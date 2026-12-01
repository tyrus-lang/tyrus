---
title: mount
description: Mount a virtual DOM component tree into a browser DOM container.
---

# mount

`mount` attaches a virtual DOM tree to an existing element in the browser DOM.

<SignatureBlock label="Signature">mount(selector: string, root: VNode): () => void</SignatureBlock>

`mount` clears the target container's existing children and renders the virtual node tree into real browser DOM elements, activating all reactive signal bindings and event listeners. It returns an idempotent unmount function that disposes the mounted reactive scope and removes its DOM nodes. Mounting again into the same container first disposes the previous tree.

## Usage

In your project's main client entrypoint (`src/main.tyr`):

```tyrus
import { mount } from "tyrus:web";
import { App } from "./App";

export const main = () => {
    const unmount = mount("#app", <App />);
    // Call unmount() when the application is no longer needed.
};
```

And in your `index.html`:

```html
<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <title>Tyrus Web Application</title>
    <link rel="stylesheet" href="./app.css">
</head>
<body>
    <div id="app"></div>
    <script type="module" src="./app.js"></script>
</body>
</html>
```

If the specified container element is not found in the DOM, `mount` logs a warning in the console.
