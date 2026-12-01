---
title: Tipo SafeHtml
description: HTML sanitizado opaco aceito por unsafeRawHtml.
---

# SafeHtml

`SafeHtml` é um tipo nativo opaco para HTML que passou por `sanitizeHtml` ou `escapeHtmlToSafeHtml`. Valores comuns de `string` não podem ser passados para `unsafeRawHtml`, tornando explícito o ponto de inserção de HTML tanto para o verificador de tipos quanto na revisão do código.

```tyrus
import { SafeHtml, escapeHtmlToSafeHtml, sanitizeHtml, unsafeRawHtml } from "tyrus:web";

const sanitized: SafeHtml = sanitizeHtml("<strong>trusted formatting</strong>");
const escapedText: SafeHtml = escapeHtmlToSafeHtml("<script>this is text</script>");
const content = <section>{unsafeRawHtml(sanitized)}{unsafeRawHtml(escapedText)}</section>;
```

Em navegadores com Trusted Types, os construtores retornam um valor `TrustedHTML` por meio da política privada `tyrus-web`. Aplicações com uma Content Security Policy que restringe nomes de políticas devem permitir `tyrus-web` na diretiva `trusted-types`. Sem Trusted Types, o runtime retorna uma string enquanto o sistema de tipos do Tyrus mantém a fronteira opaca.

<!-- @include: ../../../../.fragments/modules/web/types/safehtml.md -->
