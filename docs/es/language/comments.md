---
title: Comentarios
description: Comentarios de línea, comentarios de bloque y documentation comments en tyrus.
---

# Comentarios

tyrus soporta comentarios en estilo TypeScript. Los comentarios son descartados por el lexer y no afectan el análisis semántico ni la generación de código nativo.

## Comentarios de línea

```tyrus
// A line comment continues to the end of the current line.
const enabled: boolean = true;
```

## Comentarios de bloque

```tyrus
/* A block comment may span
   more than one physical line. */
const retries: u32 = 3;
```

## Documentation comments

Documentation comments anexan texto estructurado a declaraciones. El Language Server usa ese contenido en hover y completion.

```tyrus
/**
 * Sends a welcome message.
 * @param email Destination e-mail address.
 * @returns true when the message was accepted.
 */
function sendWelcome(email: string): boolean {
    return email.includes("@");
}
```

Tags soportadas incluyen `@param`, `@returns`, `@deprecated` y `@example`.

::: tip Comentarios dentro de strings son texto
Los delimitadores de comentario dentro de strings con comillas y template literals son contenido de string, no comentarios.
:::

```tyrus
const marker: string = "/* not a comment */";
const line: string = "// also not a comment";
```
