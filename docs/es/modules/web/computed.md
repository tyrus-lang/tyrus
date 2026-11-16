---
title: computed
description: Crea valores reactivos derivados con seguimiento automático de dependencias.
---

# computed

`computed` crea un valor reactivo de solo lectura derivado de otras señales o cálculos.

<SignatureBlock label="Firma">computed&lt;T&gt;(fn: () =&gt; T): Signal&lt;T&gt;</SignatureBlock>

El cálculo se ejecuta inmediatamente al crear `computed` y rastrea cada señal accedida durante la ejecución de `fn`. Cuando una dependencia emite una actualización, el cálculo se ejecuta de forma síncrona y guarda el resultado más reciente. Los suscriptores posteriores solo reciben una notificación cuando cambia ese resultado.

## Uso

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

## Evaluación inmediata y caché

Un valor computado se calcula inmediatamente y cada vez que cambia una dependencia rastreada. Su getter devuelve el resultado calculado más reciente sin volver a ejecutar `fn`. El runtime compara cada resultado nuevo con el anterior, por lo que los suscriptores y enlaces JSX posteriores solo se actualizan cuando cambia el resultado.
