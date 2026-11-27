---
title: For
description: Fine-grained list rendering with keyed item scopes in tyrus:web.
---

# For

`<For>` is a list-rendering component. It creates a reactive item scope for each row and can preserve row identity as a collection changes.

<SignatureBlock label="Signature">For(props: ForProps): VNode</SignatureBlock>

Import `For` to use it in JSX. Import `ForProps` only when a type annotation needs the props interface; JSX component return types are inferred.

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

Pass `keyBy` for a collection that can be reordered or filtered. The named property must be present on every item and contain a unique string or finite number. Without `keyBy`, the item position is used as the key. The optional `fallback` is rendered when the collection is empty.

When a keyed row keeps the same function component root, Tyrus reruns it when its item or index props change, while preserving its owner and local signals. Nested function components at the same traversal position and with the same function are also retained, including their owners and local signals; their own signal updates rerun the child independently of parent prop changes. Changing their function or position disposes the old instance. Calls to `signal()` in each retained component must keep the same order on every render. For compatible HTML nodes without refs, bindings, or reactive props, Tyrus reuses the DOM nodes recursively and updates static props, text, and handlers. Reactive slots and nodes with refs or bindings are replaced so their effects keep targeting the right node. If a root changes or must be replaced, Tyrus restores focus and text selection when the new tree has a matching focusable node. Changing the root component function disposes the previous scope. See [`ForProps`](./types/forprops.md) for the complete property reference.
