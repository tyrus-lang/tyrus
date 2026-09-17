---
title: HttpReply
description: API de reply HTTP tipada para controllers tyrus.
---

# HttpReply

`HttpReply<T>` es el objeto de response tipado usado por controllers HTTP.

Los controllers pueden retornar `void` o `Promise<void>`. Los controllers async inline infieren `Promise<void>` cuando se omite la anotación de retorno, y el runtime HTTP espera su finalización antes de cerrar la respuesta. Las verificaciones de envío único y de todos los caminos exitosos incluyen código a ambos lados de `await`.

## Uso

<SignatureBlock>reply.status(status: HttpStatus).send(body: T): void</SignatureBlock>



<!-- @include: ../../../.fragments/modules/http/http-reply/usage.md -->
`controller-must-send-response` valida que caminos exitosos del controller envíen una respuesta.
