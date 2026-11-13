---
title: computed
description: Crea valores reactivos derivados con seguimiento automático de dependencias.
---

# computed

`computed` crea un valor reactivo de solo lectura derivado de otras señales o cálculos.

<SignatureBlock label="Firma">computed&lt;T&gt;(fn: () =&gt; T): Signal&lt;T&gt;</SignatureBlock>

El cálculo rastrea automáticamente cualquier señal accedida durante la ejecución de `fn`. Cuando alguna de esas dependencias emite una actualización, el valor computado se vuelve a evaluar y notifica a los suscriptores.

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

## Memoización y Caché

Una señal computada se evalúa bajo demanda (lazy) y se memoriza:
- Si ninguna de las dependencias rastreadas ha cambiado, leer la señal computada devuelve el valor en caché inmediatamente sin volver a ejecutar `fn`.
- En enlaces JSX (`{total}`), las actualizaciones en el DOM solo se producen si el resultado final ha cambiado.
