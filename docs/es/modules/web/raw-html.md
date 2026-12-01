---
title: unsafeRawHtml
description: Produce un nodo de virtual DOM con HTML sin escapar mediante una API explícitamente insegura.
---

# unsafeRawHtml

`unsafeRawHtml` omite el escape automático de cadenas HTML y crea un nodo de virtual DOM con marcado HTML directo. Solo acepta el tipo opaco `SafeHtml`, que se obtiene del sanitizador de lista permitida o del escape de texto común.

<SignatureBlock label="Firma">unsafeRawHtml(html: SafeHtml): VNode</SignatureBlock>
<SignatureBlock label="Sanitizador">sanitizeHtml(html: string): SafeHtml</SignatureBlock>
<SignatureBlock label="Texto escapado">escapeHtmlToSafeHtml(text: string): SafeHtml</SignatureBlock>

Las interpolaciones estándar de texto en JSX (`{expr}`) siempre escapan caracteres especiales (`<`, `>`, `&`, `"`) para prevenir ataques de Cross-Site Scripting (XSS). `sanitizeHtml` analiza el marcado y copia solo una lista permitida de elementos y atributos de formato de texto. Elimina elementos ejecutables, atributos de controladores de eventos, estilos en línea, elementos no compatibles y esquemas de URL inseguros. Los elementos no ejecutables no compatibles se desenvuelven y conservan su texto y descendientes seguros.

## Uso

```tyrus
import { SafeHtml, escapeHtmlToSafeHtml, sanitizeHtml, unsafeRawHtml } from "tyrus:web";

export const RenderedMarkdown = () => {
    const untrustedHtml = "<strong>Bold</strong> text <img src=x onerror=alert(1)> <a href='javascript:alert(1)'>link</a>";
    const safeHtml: SafeHtml = sanitizeHtml(untrustedHtml);
    const safeText = escapeHtmlToSafeHtml("<script>shown as text</script>");

    return (
        <div class="content-box">
            {unsafeRawHtml(safeHtml)}{unsafeRawHtml(safeText)}
        </div>
    );
};
```

::: warning Aviso de Seguridad
`sanitizeHtml` usa una lista permitida conservadora, por lo que puede eliminar formato o atributos que necesite el contenido. Revisa los elementos y atributos compatibles para tu caso de uso. El verificador de tipos rechaza cadenas comunes pasadas a `unsafeRawHtml`. En navegadores con Trusted Types, el contenido sanitizado y escapado se envuelve con la política privada `tyrus-web`; la directiva `trusted-types` de Content Security Policy debe permitir ese nombre. Sin Trusted Types, `SafeHtml` sigue siendo un tipo opaco en compilación y el valor del runtime es una cadena.
:::
