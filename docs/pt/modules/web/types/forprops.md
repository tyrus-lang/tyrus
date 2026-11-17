---
title: Tipo ForProps
description: Itens e conteúdo alternativo de `<For>`.
---

# ForProps

Propriedades aceitas pelo componente de renderização de listas reativas `<For>`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `each` | `unknown` | Um array ou acessor reativo que retorna uma coleção de itens para iteração. |
| `fallback` | `unknown?` | Nó ou componente opcional exibido quando a coleção estiver vazia. |
| `keyBy` | `string?` | Propriedade própria do item que contém uma chave única de texto ou numérica finita. |

Quando `keyBy` é omitido, `<For>` usa a posição do item como chave. Informe `keyBy` para listas de objetos que podem ser reordenadas ou filtradas. As chaves devem ser únicas e estar presentes em todos os itens; chaves inválidas ou duplicadas são reportadas no console e a lista renderizada anterior permanece. Slots de itens reutilizados se movem com suas chaves. Quando a raiz de uma linha keyed é o mesmo componente de função e sua lista de filhos não muda, reordenar ou substituir o item atualiza as propriedades, incluindo `index`, preservando o owner, os signals locais e os nós DOM. Outros formatos de raiz são renderizados novamente e o escopo anterior é descartado; a reconciliação recursiva de VNodes para todos os formatos ainda está pendente.



<!-- @include: ../../../../.fragments/modules/web/types/for.md -->
