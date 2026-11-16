---
title: rawHtml
description: Produce un nodo de virtual DOM con HTML sin escapar.
---

# rawHtml

`rawHtml` omite el escape automático de cadenas HTML y crea un nodo de virtual DOM con marcado HTML directo. Pasa el contenido primero por `sanitizeHtml` cuando pueda contener texto no confiable o proporcionado externamente.

<SignatureBlock label="Firma">rawHtml(html: string)</SignatureBlock>
<SignatureBlock label="Sanitizador">sanitizeHtml(html: string): string</SignatureBlock>

Las interpolaciones estándar de texto en JSX (`{expr}`) siempre escapan caracteres especiales (`<`, `>`, `&`, `"`) para prevenir ataques de Cross-Site Scripting (XSS). `sanitizeHtml` analiza el marcado y copia solo una lista permitida de elementos y atributos de formato de texto. Elimina elementos ejecutables, atributos de controladores de eventos, estilos en línea, elementos no compatibles y esquemas de URL inseguros. Los elementos no ejecutables no compatibles se desenvuelven y conservan su texto y descendientes seguros.

## Uso

```tyrus
import { rawHtml, sanitizeHtml } from "tyrus:web";

export const RenderedMarkdown = () => {
    const untrustedHtml = "<strong>Bold</strong> text <img src=x onerror=alert(1)> <a href='javascript:alert(1)'>link</a>";
    const safeHtml = sanitizeHtml(untrustedHtml);

    return (
        <div class="content-box">
            {rawHtml(safeHtml)}
        </div>
    );
};
```

::: warning Aviso de Seguridad
`sanitizeHtml` usa una lista permitida conservadora, por lo que puede eliminar formato o atributos que necesite el contenido. Revisa los elementos y atributos compatibles para tu caso de uso. Nunca pases contenido no confiable directamente a `rawHtml`; usa `sanitizeHtml` primero.
:::
