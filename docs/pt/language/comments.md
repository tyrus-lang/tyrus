---
title: Comentários
description: Comentários de linha, comentários de bloco e documentation comments em tyrus.
---

# Comentários

tyrus suporta comentários em estilo TypeScript. Comentários são descartados pelo lexer e não afetam análise semântica nem geração de código nativo.

## Comentários de linha

```tyrus
// A line comment continues to the end of the current line.
const enabled: boolean = true;
```

## Comentários de bloco

```tyrus
/* A block comment may span
   more than one physical line. */
const retries: u32 = 3;
```

## Documentation comments

Documentation comments anexam texto estruturado a declarações. O Language Server usa esse conteúdo em hover e completion.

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

Tags suportadas incluem `@param`, `@returns`, `@deprecated` e `@example`.

::: tip Comentários dentro de strings são texto
Delimitadores de comentário dentro de strings com aspas e template literals são conteúdo de string, não comentários.
:::

```tyrus
const marker: string = "/* not a comment */";
const line: string = "// also not a comment";
```
