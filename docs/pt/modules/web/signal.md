---
title: signal
description: Crie estado reativo granular no tyrus:web.
---

# signal

`signal` cria um contêiner de estado reativo granular inicializado com um determinado valor.

<SignatureBlock label="Assinatura">signal&lt;T&gt;(initial: T): [Signal&lt;T&gt;, (value: T) =&gt; void]</SignatureBlock>

A função retorna uma tupla contendo:
1. O valor atual, com tipo `Signal<T>`: leia-o pelo nome, sem chamada. Lê-lo dentro de JSX ou de um `effect` registra esse leitor como assinante ativo.
2. Uma função setter `(value: T) => void`: ao ser chamada, atualiza o valor interno e notifica automaticamente todos os assinantes para reavaliação.

## Uso

Desestruture a tupla retornada com `const` ou `let`:

```tyrus
import { signal } from "tyrus:web";

export const Counter = () => {
    let [count, setCount] = signal<i32>(0);

    return (
        <div class="counter">
            <p>Current count: {count}</p>
            <button onClick={() => setCount(count + 1)}>Increment</button>
        </div>
    );
};
```

## Reatividade Fina

Quando um sinal é lido em interpolações JSX (`{count}`) ou atributos dinâmicos (`class={count > 0 ? "positive" : ""}`), o compilador Tyrus transforma a expressão em uma assinatura cirúrgica no DOM.

Diferente de motores que usam diff completo de Virtual DOM e re-renderizam árvores inteiras de componentes, os signals disparam atualizações exclusivamente no nó de texto ou atributo do DOM que leu o valor.

## Sinais em Props e Funções

Uma prop lida dentro do JSX ou de um atributo acompanha o sinal que recebeu, e o mesmo vale para a chamada de uma função que lê um sinal. Um valor guardado numa `const` enquanto o componente executa é lido uma vez e continua como estava:

<!-- @include: ../../../.fragments/modules/web/signal/props.md -->

## Atualização Funcional do Setter

O setter também aceita uma função transformadora que recebe o valor anterior e retorna o próximo valor:

```tyrus
setCount((prev: i32) => prev + 1);
```

## Armazenar Funções como Valores

O setter interpreta uma função recebida como atualizador. Use `setSignalValue` quando a própria função for o valor a armazenar:

```tyrus
import { setSignalValue, signal } from "tyrus:web";

let [callback, setCallback] = signal<() => string>(() => "initial");
setSignalValue(setCallback, () => "stored");
```

## untrack

O helper `untrack` executa um callback sem registrar leituras de sinais como dependências reativas:

```tyrus
import { effect, signal, untrack } from "tyrus:web";

let [count, setCount] = signal<i32>(0);
let [logging, setLogging] = signal<boolean>(true);

effect((): void => {
    const isLoggingEnabled: boolean = untrack((): boolean => logging);
    if (isLoggingEnabled) {
        print("Count: " + String(count));
    }
});
```

## createRoot

Cria uma raiz de computação reativa isolada que não é rastreada por nenhum effect pai. O callback recebe um descartador e um registrador de limpeza vinculado à raiz. O registrador continua seguro após `await` e executa a limpeza imediatamente se a raiz já tiver sido descartada:

```tyrus
import { createRoot, effect, signal } from "tyrus:web";

type CleanupRegistrar = (cleanup: () => void) => void;

const initializeRoot = (disposeRoot: () => void, registerCleanup: CleanupRegistrar): (() => void) => {
    let [count, setCount] = signal<i32>(0);
    effect((): void => {
        print("Root count: " + String(count));
    });
    registerCleanup((): void => print("Root resource released"));
    return disposeRoot;
};
const dispose = createRoot(initializeRoot);

// Dispose all reactive computations inside the root:
dispose();
```
