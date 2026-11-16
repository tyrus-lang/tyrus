---
title: computed
description: Crie valores reativos derivados com rastreamento automático de dependências.
---

# computed

`computed` cria um valor reativo de somente leitura derivado de outros sinais ou cálculos.

<SignatureBlock label="Assinatura">computed&lt;T&gt;(fn: () =&gt; T): Signal&lt;T&gt;</SignatureBlock>

O cálculo é executado imediatamente quando `computed` é criado e rastreia cada sinal acessado durante a execução de `fn`. Quando uma dependência emite uma atualização, o cálculo é executado de forma síncrona e armazena o resultado mais recente. Os assinantes subsequentes são notificados apenas quando esse resultado muda.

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

## Avaliação imediata e cache

Um valor computado é calculado imediatamente e sempre que uma dependência rastreada muda. Seu getter retorna o resultado calculado mais recentemente sem executar `fn` novamente. O runtime compara cada resultado novo com o anterior, então os assinantes e bindings JSX subsequentes só são atualizados quando o resultado muda.
