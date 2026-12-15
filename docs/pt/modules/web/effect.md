---
title: effect
description: Execute efeitos colaterais que rastreiam dependências reativas automaticamente.
---

# effect

`effect` executa uma função de efeito colateral que rastreia os sinais lidos durante sua execução e é re-executada sempre que algum desses sinais muda.

<SignatureBlock label="Assinatura">effect(fn: () =&gt; void | (() =&gt; void)): void</SignatureBlock>

`effect` roda sincronamente na inicialização para capturar as dependências iniciais e agenda re-execuções sempre que um sinal observado emitir um novo valor.

## Uso

A cada reexecução, o efeito substitui seu conjunto de dependências pelos sinais lidos naquela execução. Os callbacks `onCleanup` e efeitos criados durante a execução atual são descartados antes da próxima. Efeitos criados dentro de `createRoot` ou `mount` também são descartados quando seu owner é encerrado.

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

## Função de Limpeza (Cleanup)

O callback de um efeito pode opcionalmente retornar uma função de limpeza. Se fornecida, a função de limpeza é chamada imediatamente antes da re-execução do efeito e quando o componente for desmontado:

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

Isso garante que timers, ouvintes de eventos, websockets ou conexões externas sejam descartados adequadamente sem vazamento de memória.
