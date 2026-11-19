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

Quando `keyBy` é omitido, `<For>` usa a posição do item como chave. Informe `keyBy` para listas de objetos que podem ser reordenadas ou filtradas. As chaves devem ser únicas e estar presentes em todos os itens; chaves inválidas ou duplicadas são reportadas no console e a lista renderizada anterior permanece. Slots de itens reutilizados se movem com suas chaves. Quando uma linha keyed mantém o mesmo componente de função como raiz, substituir seu item atualiza as propriedades, incluindo `index`, preservando seu owner e seus signals locais. Componentes de função aninhados na mesma posição de percurso e com a mesma função também preservam seus owners e signals locais; trocar a função ou a posição descarta a instância anterior. As chamadas de `signal()` devem preservar a mesma ordem em cada componente mantido. Nós HTML compatíveis são reconciliados recursivamente; nós com refs, bindings ou propriedades reativas são substituídos para manter seus effects associados aos nós corretos. Trocar o formato da raiz descarta o escopo anterior do item.



<!-- @include: ../../../../.fragments/modules/web/types/for.md -->
