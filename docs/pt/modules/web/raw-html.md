---
title: rawHtml
description: Produza um nó de virtual DOM com HTML não escapado.
---

# rawHtml

`rawHtml` ignora o escape automático de strings HTML e cria um nó de virtual DOM com marcação HTML direta.

<SignatureBlock label="Assinatura">rawHtml(html: string): VNode</SignatureBlock>

Interpolações padrão de texto em JSX (`{expr}`) sempre sanitizam e convertem caracteres especiais (`<`, `>`, `&`, `"`) em entidades seguras para evitar vulnerabilidades de Cross-Site Scripting (XSS). `rawHtml` oferece uma via explícita quando HTML pré-renderizado e confiável precisa ser inserido no DOM.

## Uso

```tyrus
import { rawHtml } from "tyrus:web";

export const RenderedMarkdown = () => {
    const trustedHtml = "<strong>Bold</strong> text and <em>emphasis</em>";

    return (
        <div class="content-box">
            {rawHtml(trustedHtml)}
        </div>
    );
};
```

::: warning Aviso de Segurança
Nunca passe entrada não validada de usuários diretamente para `rawHtml`. Fazer isso expõe sua aplicação a ataques de injeção de script (XSS).
:::
