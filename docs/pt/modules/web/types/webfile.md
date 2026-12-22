---
title: Tipo WebFile
description: Um arquivo que o visitante escolheu ou soltou na página.
---

# WebFile

Um arquivo que o visitante escolheu num `<input type="file">` ou soltou na página, lido de `files` de [`EventTarget`](./eventtarget.md) ou de [`DataTransfer`](./datatransfer.md):

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `name` | `string` | Nome do arquivo, sem a pasta. |
| `type` | `string` | Tipo de mídia, como `"image/png"`, ou uma string vazia quando desconhecido. |
| `size` | `i64` | Tamanho em bytes. |
| `lastModified` | `i64` | Última alteração, em milissegundos desde 1970. |

<!-- @include: ../../../../.fragments/modules/web/types/webfile.md -->
