---
title: For
description: Renderização granular de listas com escopos de itens identificados por chave em tyrus:web.
---

# For

`<For>` é um componente de renderização de listas. Ele cria um escopo reativo para cada linha e pode preservar a identidade das linhas quando a coleção muda.

<SignatureBlock label="Assinatura">For(props: ForProps): VNode</SignatureBlock>

Importe `For` para usá-lo em JSX. Importe `ForProps` somente quando uma anotação de tipo precisar da interface das propriedades; o tipo de retorno dos componentes JSX é inferido.

```tyr
import { For } from "tyrus:web";

interface Todo { id: i32; label: string; }
const todos: Todo[] = [{ id: 1, label: "Ship the page" }];

export const TodoList = () => (
    <For each={todos} keyBy="id" fallback={<p>No tasks</p>}>
        {(todo: Todo, index: usize) => <li>{index + 1}: {todo.label}</li>}
    </For>
);
```

Defina `keyBy` para coleções que podem ser reordenadas ou filtradas. A propriedade indicada deve existir em todos os itens e conter uma string única ou um número finito único. Sem `keyBy`, a posição do item é usada como chave. O `fallback` opcional é exibido quando a coleção está vazia.

Quando uma linha keyed mantém o mesmo componente de função como raiz, o Tyrus o executa novamente quando as propriedades do item ou do índice mudam, preservando seu owner e seus signals locais. Componentes de função aninhados na mesma posição de percurso e com a mesma função também são mantidos, incluindo seus owners e signals locais; as atualizações dos signals próprios renderizam o filho sem depender de mudanças nas propriedades do pai. Trocar a função ou a posição descarta a instância anterior. As chamadas de `signal()` em cada componente mantido devem preservar a mesma ordem em cada renderização. Para nós HTML compatíveis, sem refs, bindings ou propriedades reativas, o Tyrus reutiliza os nós DOM recursivamente e atualiza propriedades estáticas, texto e handlers. Slots reativos e nós com refs ou bindings são substituídos para que seus effects continuem apontando para o nó correto. Se uma raiz mudar ou precisar ser substituída, o Tyrus restaura o foco e a seleção de texto quando a nova árvore tem um nó focável correspondente. Trocar a função do componente raiz descarta o escopo anterior. Consulte [`ForProps`](./types/forprops.md) para a referência completa das propriedades.
