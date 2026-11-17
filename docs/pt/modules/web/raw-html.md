---
title: unsafeRawHtml
description: Produza um nó de virtual DOM com HTML não escapado por uma API explicitamente insegura.
---

# unsafeRawHtml

`unsafeRawHtml` ignora o escape automático de strings HTML e cria um nó de virtual DOM com marcação HTML direta. O prefixo `unsafe` marca uma fronteira de injeção de HTML: a função aceita qualquer string e não verifica se ela foi sanitizada. Passe o conteúdo por `sanitizeHtml` primeiro quando ele puder conter texto não confiável ou fornecido externamente.

<SignatureBlock label="Assinatura">unsafeRawHtml(html: string): VNode</SignatureBlock>
<SignatureBlock label="Sanitizador">sanitizeHtml(html: string): string</SignatureBlock>

Interpolações padrão de texto em JSX (`{expr}`) sempre escapam caracteres especiais (`<`, `>`, `&`, `"`) para evitar vulnerabilidades de Cross-Site Scripting (XSS). `sanitizeHtml` analisa a marcação e copia apenas uma lista permitida de elementos e atributos de formatação de texto. Ele remove elementos executáveis, atributos de manipuladores de eventos, estilos inline, elementos não compatíveis e esquemas de URL inseguros. Elementos não executáveis não compatíveis são removidos, mantendo o texto e os descendentes seguros.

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

::: warning Aviso de Segurança
`sanitizeHtml` usa uma lista permitida conservadora, então pode remover formatação ou atributos necessários ao seu conteúdo. Revise os elementos e atributos compatíveis para seu caso de uso. Nunca passe conteúdo não confiável diretamente para `unsafeRawHtml`; use `sanitizeHtml` antes. A sanitização continua sendo responsabilidade do chamador porque o compilador ainda representa strings sanitizadas e comuns com o mesmo tipo.
:::
