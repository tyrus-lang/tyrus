---
title: clipboardRead
description: Lee el texto actual del portapapeles del sistema mediante el módulo nativo tyrus:os.
---

# clipboardRead

`clipboardRead` lee el texto actual del portapapeles del sistema.

<SignatureBlock label="Firma">clipboardRead(): string?</SignatureBlock>



<!-- @include: ../../../.fragments/modules/os/usage-clipboard-read.md -->
Devuelve ausencia, no un error, si el portapapeles está vacío, contiene contenido que no es texto (una imagen, una lista de archivos), o no se puede alcanzar (sin servicio de portapapeles, ej.: una máquina headless). Consulta [`clipboardWrite`](./clipboard-write.md) para una advertencia relacionada de tiempo específica de X11 al leer de vuelta un valor que este mismo programa acaba de escribir.
