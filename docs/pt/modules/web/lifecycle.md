---
title: Ciclo de Vida (onMount e onCleanup)
description: Registre retornos de chamada de ciclo de vida e manipuladores de limpeza reativa no tyrus:web.
---

# onMount & onCleanup

O `tyrus:web` fornece primitivas de ciclo de vida projetadas para aplicações reativas de granularidade fina: `onMount` executa uma única vez após o componente ser montado no DOM, e `onCleanup` roda quando uma computação reativa é reavaliada ou quando o componente é desmontado.

## onMount

O `onMount` agenda um callback para rodar uma única vez logo após o componente ter sido montado no navegador. É ideal para inicializar contextos de Canvas/WebGL, configurar ouvintes de eventos da janela ou disparar o carregamento assíncrono inicial de dados.

### Assinatura

```tyrus
function onMount<T>(fn: () => T): void
```

O callback pode ser síncrono ou assíncrono (`async () => Promise<void>`). Se ele retornar uma função de limpeza, ela é automaticamente registrada para execução ao desmontar.

### Exemplo

```tyrus
import { onMount, signal } from "tyrus:web";

export const Clock = () => {
    let [time, setTime] = signal<string>("Carregando...");

    onMount(() => {
        const update = () => {
            setTime(new Date().toLocaleTimeString());
        };
        update();
        const intervalId = setInterval(update, 1000);

        // Retornar uma funcao de limpeza registra o cleanup automaticamente
        return () => {
            clearInterval(intervalId);
        };
    });

    return (
        <div class="clock-card">
            <span>Hora atual: {time}</span>
        </div>
    );
};
```

## onCleanup

O `onCleanup` registra um callback de descarte que executa quando o escopo reativo circundante (como um `effect`) roda novamente ou quando o componente sai de tela.

### Assinatura

```tyrus
function onCleanup(fn: () => void): void
```

### Exemplo

```tyrus
import { effect, onCleanup, signal } from "tyrus:web";

export const WindowTracker = () => {
    let [width, setWidth] = signal<i32>(0);

    effect(() => {
        const handleResize = () => {
            setWidth(window.innerWidth as i32);
        };
        window.addEventListener("resize", handleResize);

        onCleanup(() => {
            window.removeEventListener("resize", handleResize);
        });
    });

    return (
        <p>Largura da janela: {width}px</p>
    );
};
```
