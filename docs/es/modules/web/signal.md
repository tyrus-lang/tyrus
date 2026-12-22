---
title: signal
description: Crea estado reactivo granular en tyrus:web.
---

# signal

`signal` crea un contenedor de estado reactivo de granularidad fina inicializado con un valor dado.

<SignatureBlock label="Firma">signal&lt;T&gt;(initial: T): [Signal&lt;T&gt;, (value: T) =&gt; void]</SignatureBlock>

La función devuelve una tupla que contiene:
1. El valor actual, con tipo `Signal<T>`: léelo por su nombre, sin llamada. Leerlo dentro de JSX o de un `effect` registra a ese lector como suscriptor activo.
2. Una función setter `(value: T) => void`: al invocarse, actualiza el valor interno y notifica automáticamente a todos los suscriptores.

## Uso

Desestructure la tupla devuelta con `const` o `let`:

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

## Reactividad Fina

Cuando una señal se lee dentro de interpolaciones JSX (`{count}`) o atributos dinámicos (`class={count > 0 ? "positive" : ""}`), el compilador de Tyrus genera una suscripción directa en el DOM.

A diferencia de los motores con reconciliación de Virtual DOM completo que re-renderizan subárboles enteros, los signals disparan actualizaciones exclusivamente en el nodo de texto o atributo que leyó la señal.

## Señales en Props y Funciones

Una prop leída dentro del JSX o de un atributo sigue a la señal que recibió, y lo mismo vale para la llamada a una función que lee una señal. Un valor guardado en una `const` mientras el componente se ejecuta se lee una vez y queda como estaba:

<!-- @include: ../../../.fragments/modules/web/signal/props.md -->

## Actualización Funcional del Setter

El setter también acepta una función transformadora que recibe el valor anterior y devuelve el siguiente valor:

```tyrus
setCount((prev: i32) => prev + 1);
```

## Almacenar Funciones como Valores

El setter interpreta una función recibida como actualizador. Usa `setSignalValue` cuando la propia función sea el valor que se debe almacenar:

```tyrus
import { setSignalValue, signal } from "tyrus:web";

let [callback, setCallback] = signal<() => string>(() => "initial");
setSignalValue(setCallback, () => "stored");
```

## untrack

La función de ayuda `untrack` ejecuta un callback sin registrar las lecturas de señales como dependencias reactivas:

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

Crea una raíz de computación reactiva aislada que no sigue ningún efecto padre. El callback recibe un descartador y un registrador de limpieza asociado a la raíz. El registrador sigue siendo seguro después de `await` y ejecuta la limpieza inmediatamente si la raíz ya se descartó:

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
