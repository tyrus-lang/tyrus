---
title: computed
description: Crie valores reativos derivados com rastreamento automático de dependências.
---

# computed

`computed` cria um valor reativo de somente leitura derivado de outros sinais ou cálculos.

<SignatureBlock label="Assinatura">computed&lt;T&gt;(fn: () =&gt; T): Signal&lt;T&gt;</SignatureBlock>

O cálculo rastreia automaticamente qualquer sinal acessado durante a execução de `fn`. Quando qualquer uma dessas dependências emite uma atualização, o valor computado é reavaliado e notifica os assinantes subsequentes.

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

## Memoização e Cache

Um sinal computado é avaliado de forma sob demanda (lazy) e memoizado:
- Se nenhuma das dependências rastreadas mudou, ler o sinal computado retorna o valor em cache imediatamente sem re-executar `fn`.
- Em bindings JSX (`{total}`), as atualizações no DOM só ocorrem se o resultado final computado for diferente do anterior.
