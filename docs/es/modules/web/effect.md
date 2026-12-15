---
title: effect
description: Ejecuta efectos secundarios que rastrean dependencias reactivas automáticamente.
---

# effect

`effect` ejecuta una función de efecto secundario que rastrea las señales leídas durante su ejecución y se vuelve a ejecutar cuando alguna de esas señales cambia.

<SignatureBlock label="Firma">effect(fn: () =&gt; void | (() =&gt; void)): void</SignatureBlock>

`effect` se ejecuta sincrónicamente en la inicialización para registrar dependencias iniciales y programa re-ejecuciones cuando una señal observada emite un nuevo valor.

## Uso

En cada reejecución, el efecto reemplaza su conjunto de dependencias por las señales leídas durante esa ejecución. Los callbacks `onCleanup` y los efectos creados en la ejecución actual se eliminan antes de la siguiente. Los efectos creados dentro de `createRoot` o `mount` también se eliminan cuando se descarta su owner.

```tyrus
import { effect, FormEvent, signal } from "tyrus:web";

export const LoggerComponent = () => {
    let [query, setQuery] = signal<string>("tyrus");

    effect(() => {
        print(`Search query changed to: ${query}`);
    });

    return (
        <div>
            <input value={query} onInput={(e: FormEvent) => setQuery(e.target.value)} />
        </div>
    );
};
```

## Función de Limpieza (Cleanup)

El callback de un efecto puede devolver opcionalmente una función de limpieza. Si se proporciona, se invoca inmediatamente antes de la siguiente ejecución del efecto o cuando el componente se desmonte:

```tyrus
effect(() => {
    const timerId = setInterval(() => {
        tick();
    }, 1000);

    return () => {
        clearInterval(timerId);
    };
});
```

Esto garantiza que temporizadores, escuchadores de eventos o conexiones externas se liberen de forma limpia sin fugas de memoria.
