---
title: computed
description: Create derived reactive computations with automatic dependency tracking.
---

# computed

`computed` creates a read-only reactive value derived from other signals or computations.

<SignatureBlock label="Signature">computed&lt;T&gt;(fn: () =&gt; T): Signal&lt;T&gt;</SignatureBlock>

The computation runs immediately when `computed` is created and tracks every signal accessed during the execution of `fn`. Whenever a dependency emits an update, the computation runs synchronously and stores the latest result. Downstream subscribers are notified only when that result changes.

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

## Eager Evaluation and Caching

A computed value is evaluated immediately and whenever one of its tracked dependencies changes. Its getter returns the most recently calculated result without executing `fn` again. The runtime compares each new result with the previous result, so downstream subscribers and JSX bindings update only when the result changes.
