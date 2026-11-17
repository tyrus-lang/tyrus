---
title: unsafeRawHtml
description: Produce un nodo de virtual DOM con HTML sin escapar mediante una API explícitamente insegura.
---

# unsafeRawHtml

`unsafeRawHtml` omite el escape automático de cadenas HTML y crea un nodo de virtual DOM con marcado HTML directo. El prefijo `unsafe` marca un límite de inyección de HTML: la función acepta cualquier cadena y no comprueba si está sanitizada. Pasa el contenido primero por `sanitizeHtml` cuando pueda contener texto no confiable o proporcionado externamente.

<SignatureBlock label="Firma">unsafeRawHtml(html: string): VNode</SignatureBlock>
<SignatureBlock label="Sanitizador">sanitizeHtml(html: string): string</SignatureBlock>

Las interpolaciones estándar de texto en JSX (`{expr}`) siempre escapan caracteres especiales (`<`, `>`, `&`, `"`) para prevenir ataques de Cross-Site Scripting (XSS). `sanitizeHtml` analiza el marcado y copia solo una lista permitida de elementos y atributos de formato de texto. Elimina elementos ejecutables, atributos de controladores de eventos, estilos en línea, elementos no compatibles y esquemas de URL inseguros. Los elementos no ejecutables no compatibles se desenvuelven y conservan su texto y descendientes seguros.

## Uso

```tyrus
import { sanitizeHtml, unsafeRawHtml } from "tyrus:web";

export const RenderedMarkdown = () => {
    const untrustedHtml = "<strong>Bold</strong> text <img src=x onerror=alert(1)> <a href='javascript:alert(1)'>link</a>";
    const safeHtml = sanitizeHtml(untrustedHtml);

    return (
        <div class="content-box">
            {unsafeRawHtml(safeHtml)}
        </div>
    );
};
```

::: warning Aviso de Seguridad
`sanitizeHtml` usa una lista permitida conservadora, por lo que puede eliminar formato o atributos que necesite el contenido. Revisa los elementos y atributos compatibles para tu caso de uso. Nunca pases contenido no confiable directamente a `unsafeRawHtml`; usa `sanitizeHtml` primero. La sanitización sigue siendo responsabilidad del llamador porque el compilador todavía representa las cadenas sanitizadas y las comunes con el mismo tipo.
:::
