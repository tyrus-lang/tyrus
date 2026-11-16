```tyr
import { For } from "tyrus:web";

interface Todo { id: i32; label: string; }
const todos: Todo[] = [{ id: 1, label: "Ship the page" }];

export const TodoList = () => (
    <For each={todos} keyBy="id" fallback={<p>No tasks</p>}>
        {(todo: Todo) => <li>{todo.label}</li>}
    </For>
);
```
