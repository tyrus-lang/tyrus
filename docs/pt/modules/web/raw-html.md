---
title: unsafeRawHtml
description: Produza um nó de virtual DOM com HTML não escapado por uma API explicitamente insegura.
---

# unsafeRawHtml

`unsafeRawHtml` ignora o escape automático de strings HTML e cria um nó de virtual DOM com marcação HTML direta. A função aceita somente o tipo opaco `SafeHtml`, produzido pelo sanitizador de lista permitida ou pelo escape de texto comum.

<SignatureBlock label="Assinatura">unsafeRawHtml(html: SafeHtml): VNode</SignatureBlock>
<SignatureBlock label="Sanitizador">sanitizeHtml(html: string): SafeHtml</SignatureBlock>
<SignatureBlock label="Texto escapado">escapeHtmlToSafeHtml(text: string): SafeHtml</SignatureBlock>

Interpolações padrão de texto em JSX (`{expr}`) sempre escapam caracteres especiais (`<`, `>`, `&`, `"`) para evitar vulnerabilidades de Cross-Site Scripting (XSS). `sanitizeHtml` analisa a marcação e copia apenas uma lista permitida de elementos e atributos de formatação de texto. Ele remove elementos executáveis, atributos de manipuladores de eventos, estilos inline, elementos não compatíveis e esquemas de URL inseguros. Elementos não executáveis não compatíveis são removidos, mantendo o texto e os descendentes seguros.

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

::: warning Aviso de Segurança
`sanitizeHtml` usa uma lista permitida conservadora, então pode remover formatação ou atributos necessários ao seu conteúdo. Revise os elementos e atributos compatíveis para seu caso de uso. O verificador de tipos rejeita strings comuns passadas a `unsafeRawHtml`. Em navegadores com Trusted Types, o conteúdo sanitizado e escapado é encapsulado pela política privada `tyrus-web`; a diretiva `trusted-types` da Content Security Policy deve permitir esse nome. Sem Trusted Types, `SafeHtml` continua sendo um tipo opaco em compilação e o valor de runtime é uma string.
:::
