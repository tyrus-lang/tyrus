---
title: openUrl
description: Abra uma URL com o manipulador padrão da plataforma através do módulo nativo tyrus:os.
---

# openUrl

`openUrl` abre `url` com o manipulador padrão da plataforma (navegador, cliente de e-mail etc.) — o mesmo efeito de clicar duas vezes num link.

<!-- @include: ../../../.fragments/modules/os/usage-open-url.md -->

## Assinatura

```tyrus
openUrl(url: string): void throws OsError
```

Lança `OsError` (`code: "ERR_OS_NO_HANDLER"`) se nenhum aplicativo está registrado para abrir `url`. Veja [Interfaces e Enums](./types.md) para os campos de `OsError`.
