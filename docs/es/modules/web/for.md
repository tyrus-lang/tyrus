---
title: For
description: Renderizado granular de listas con ámbitos de elementos identificados por clave en tyrus:web.
---

# For

`<For>` es un componente para renderizar listas. Crea un ámbito reactivo para cada fila y puede preservar la identidad de las filas cuando cambia la colección.

<SignatureBlock label="Firma">For(props: ForProps): VNode</SignatureBlock>

Importa `For` para usarlo en JSX. Importa `ForProps` solo cuando una anotación de tipo necesite la interfaz de propiedades; el tipo de retorno de los componentes JSX se infiere.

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

Usa `keyBy` para colecciones que puedan reordenarse o filtrarse. La propiedad indicada debe existir en todos los elementos y contener una cadena única o un número finito único. Sin `keyBy`, se usa la posición del elemento como clave. El `fallback` opcional se muestra cuando la colección está vacía.

Cuando una fila keyed conserva el mismo componente de función como raíz, Tyrus vuelve a ejecutarlo cuando cambian las propiedades del elemento o del índice, preservando su owner y sus señales locales. Los componentes de función anidados en la misma posición de recorrido y con la misma función también se conservan, incluidos sus owners y señales locales; las actualizaciones de sus propias señales vuelven a renderizar el hijo sin depender de cambios en las propiedades del padre. Cambiar la función o la posición descarta la instancia anterior. Las llamadas a `signal()` en cada componente conservado deben mantener el mismo orden en cada renderizado. Para nodos HTML compatibles sin refs, bindings ni propiedades reactivas, Tyrus reutiliza los nodos DOM de forma recursiva y actualiza propiedades estáticas, texto y handlers. Los slots reactivos y los nodos con refs o bindings se reemplazan para que sus efectos sigan apuntando al nodo correcto. Si una raíz cambia o debe reemplazarse, Tyrus restaura el foco y la selección de texto cuando el nuevo árbol tiene un nodo enfocable correspondiente. Cambiar la función del componente raíz descarta el ámbito anterior. Consulta [`ForProps`](./types/forprops.md) para ver la referencia completa de propiedades.
