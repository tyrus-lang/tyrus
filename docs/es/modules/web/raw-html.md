---
title: rawHtml
description: Produce un nodo de virtual DOM con HTML sin escapar.
---

# rawHtml

`rawHtml` omite el escape automático de cadenas HTML y crea un nodo de virtual DOM con marcado HTML directo.

<SignatureBlock label="Firma">rawHtml(html: string): VNode</SignatureBlock>

Las interpolaciones estándar de texto en JSX (`{expr}`) siempre sanitizan y escapan caracteres especiales (`<`, `>`, `&`, `"`) para prevenir ataques de Cross-Site Scripting (XSS). `rawHtml` proporciona una vía explícita cuando se debe insertar marcado HTML de confianza y pre-renderizado.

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

::: warning Aviso de Seguridad
Nunca pase entradas de usuario sin validar directamente a `rawHtml`. Hacerlo expone su aplicación a vulnerabilidades de inyección XSS.
:::
