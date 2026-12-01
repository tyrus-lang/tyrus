---
title: Tipo VirtualForProps
description: Janela de altura fixa, chave estável e opções do contêiner de `<VirtualFor>`.
---

# VirtualForProps

Propriedades aceitas pelo componente de virtualização de listas com altura fixa `<VirtualFor>`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `each` | `unknown` | Um array ou accessor reativo que retorna a coleção. |
| `itemHeight` | `i32` | Altura fixa e positiva da linha em pixels. |
| `height` | `i32` | Altura positiva da área de rolagem em pixels. |
| `keyBy` | `string` | Propriedade própria do item com chave única em string ou número finito. |
| `overscan` | `i32?` | Inteiro de 0 a 1000; linhas adicionais renderizadas antes e depois da área visível, padrão 3. |
| `fallback` | `unknown?` | Conteúdo opcional para coleção vazia. |
| `className` | `string?` | Classe aplicada ao contêiner de rolagem. |
| `aria-label` | `string?` | Rótulo acessível aplicado ao contêiner de rolagem. |

O callback de renderização recebe `(item, originalIndex)`. As linhas devem manter a altura declarada; este componente não mede linhas de altura variável.



<!-- @include: ../../../../.fragments/modules/web/types/virtualforprops.md -->
