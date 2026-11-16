---
title: mount
description: Monta un árbol de componentes de virtual DOM en un contenedor del DOM del navegador.
---

# mount

`mount` conecta un árbol de Virtual DOM a un elemento existente en el DOM del navegador.

<SignatureBlock label="Firma">mount(selector: string, root: VNode): () => void</SignatureBlock>

`mount` vacía los hijos existentes del contenedor de destino y renderiza el árbol de nodos virtuales en elementos reales del navegador, activando las suscripciones reactivas y los controladores de eventos. Devuelve una función de desmontaje idempotente que elimina el ámbito reactivo montado y sus nodos del DOM. Una nueva llamada sobre el mismo contenedor desmonta primero el árbol anterior.

## Uso

En el punto de entrada principal del cliente (`src/main.tyr`):

```tyrus
import { mount } from "tyrus:web";
import { App } from "./App";

export const main = () => {
    const unmount = mount("#app", <App />);
    // Call unmount() when the application is no longer needed.
};
```

Y en su archivo `index.html`:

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

Si el elemento contenedor especificado no se encuentra en el DOM, `mount` emite una advertencia en la consola.
