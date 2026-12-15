---
title: Tipo LocationInfo
description: Caminho, query e fragmento atuais retornados por `location`.
---

# LocationInfo

Visão reativa da URL atual retornada por [`location`](../router-primitives.md#location). Ler um membro dentro de JSX ou de um `effect` inscreve a leitura na navegação:

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `pathname` | `string` | O caminho atual da rota, sem a base do roteador. |
| `search` | `() => string` | A query string, incluindo `?`, ou uma string vazia. |
| `hash` | `() => string` | O fragmento, incluindo `#`, ou uma string vazia. |

Importe `LocationInfo` pelo nome para ler seus membros, como qualquer interface de um módulo `tyrus:*`.

<!-- @include: ../../../../.fragments/modules/web/router-primitives/location.md -->
