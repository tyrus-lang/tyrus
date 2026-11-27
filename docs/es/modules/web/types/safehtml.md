---
title: Tipo SafeHtml
description: HTML sanitizado opaco aceptado por unsafeRawHtml.
---

# SafeHtml

`SafeHtml` es un tipo nativo opaco para HTML que pasó por `sanitizeHtml` o `escapeHtmlToSafeHtml`. Los valores `string` comunes no se pueden pasar a `unsafeRawHtml`, por lo que el punto de inserción de HTML queda explícito para el verificador de tipos y durante la revisión del código.

```tyrus
import { SafeHtml, escapeHtmlToSafeHtml, sanitizeHtml, unsafeRawHtml } from "tyrus:web";

const sanitized: SafeHtml = sanitizeHtml("<strong>trusted formatting</strong>");
const escapedText: SafeHtml = escapeHtmlToSafeHtml("<script>this is text</script>");
const content = <section>{unsafeRawHtml(sanitized)}{unsafeRawHtml(escapedText)}</section>;
```

En navegadores con Trusted Types, los constructores devuelven un valor `TrustedHTML` mediante la política privada `tyrus-web`. Las aplicaciones con una Content Security Policy que restrinja los nombres de políticas deben permitir `tyrus-web` en la directiva `trusted-types`. Sin Trusted Types, el runtime devuelve una cadena mientras el sistema de tipos de Tyrus conserva el límite opaco.

<!-- @include: ../../../../.fragments/modules/web/types/safehtml.md -->
