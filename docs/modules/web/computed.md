---
title: computed
description: Create derived reactive computations with automatic dependency tracking.
---

# computed

`computed` creates a read-only reactive value derived from other signals or computations.

<SignatureBlock label="Signature">computed&lt;T&gt;(fn: () =&gt; T): Signal&lt;T&gt;</SignatureBlock>

The computation automatically tracks every signal accessed during the execution of `fn`. Whenever any of those dependencies emit an update, the computed value re-evaluates and notifies downstream subscribers.

## Usage

```tyrus
import { signal, computed } from "tyrus:web";

export const PriceCalculator = () => {
    let [quantity, setQuantity] = signal<i32>(2);
    let [unitPrice, setUnitPrice] = signal<i32>(25);

    const total = computed(() => quantity() * unitPrice());

    return (
        <div class="calculator">
            <p>Quantity: {quantity}</p>
            <p>Total Price: ${total}</p>
            <button onClick={() => setQuantity(quantity() + 1)}>Add Item</button>
        </div>
    );
};
```

## Memoization and Caching

A computed signal is lazily evaluated and memoized:
- If none of its tracked dependencies have changed, reading the computed signal returns the cached value immediately without re-executing `fn`.
- When passed into JSX bindings (`{total}`), DOM updates trigger only if the computed result actually changes.
