---
title: openUrl
description: Abre una URL con el manejador predeterminado de la plataforma mediante el módulo nativo tyrus:os.
---

# openUrl

`openUrl` abre `url` con el manejador predeterminado de la plataforma (navegador, cliente de correo, etc.) — el mismo efecto que hacer doble clic en un enlace.

<!-- @include: ../../../.fragments/modules/os/usage-open-url.md -->

## Firma

```tyrus
openUrl(url: string): void throws OsError
```

Lanza `OsError` (`code: "ERR_OS_NO_HANDLER"`) si no hay ninguna aplicación registrada para abrir `url`. Consulta [Interfaces y Enums](./types.md) para los campos de `OsError`.
