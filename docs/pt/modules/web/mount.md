---
title: mount
description: Monte uma árvore de componentes virtual DOM em um contêiner do DOM do navegador.
---

# mount

`mount` anexa uma árvore de Virtual DOM a um elemento existente no DOM do navegador.

<SignatureBlock label="Assinatura">mount(selector: string, root: VNode): void</SignatureBlock>

`mount` limpa os filhos existentes do contêiner alvo e renderiza a árvore de nós virtuais em elementos reais do navegador, ativando todas as ligações reativas de sinais e ouvintes de eventos.

## Uso

No ponto de entrada principal do cliente (`src/main.tyr`):

```tyrus
import { mount } from "tyrus:web";
import { App } from "./App";

export const main = () => {
    mount("#app", <App />);
};
```

E no seu `index.html`:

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

Se o elemento de contêiner especificado não for encontrado no DOM, `mount` registra um aviso no console.
