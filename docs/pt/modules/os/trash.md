---
title: trash
description: Mova um caminho para a lixeira da plataforma através do módulo nativo tyrus:os.
---

# trash

`trash` move `path` para a lixeira da plataforma — recuperável, diferente de excluir diretamente.

<!-- @include: ../../../.fragments/modules/os/usage-trash.md -->

## Assinatura

```tyrus
trash(path: string): void throws OsError
```

Lança `OsError` (`code: "ERR_OS_TRASH_FAILED"`) se `path` não existe ou não pode ser movido para a lixeira. Veja [Interfaces e Enums](./types.md) para os campos de `OsError`.
