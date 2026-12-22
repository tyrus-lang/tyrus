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
import { WebDate, clearInterval, currentDate, onMount, setInterval, signal } from "tyrus:web";

export const Clock = () => {
    let [time, setTime] = signal<string>("Loading...");

    onMount(() => {
        const update = () => {
            const now = currentDate();
            setTime(`${now.hour}:${now.minute}:${now.second}`);
        };
        update();
        const intervalId = setInterval(update, 1000);

        // Returning a cleanup function automatically registers it
        return () => {
            clearInterval(intervalId);
        };
    });

    return (
        <div class="clock-card">
            <span>Current time: {time}</span>
        </div>
    );
};
```

Timers criados enquanto há um escopo reativo ativo são cancelados automaticamente quando esse escopo é descartado. Isso inclui timers criados dentro de `onMount` e `effect`; chamar `clearInterval` ou `clearTimeout` antes também remove o timer da lista de limpeza do escopo, e um timeout libera sua propriedade assim que é executado.

Um timer pertence ao componente cujo código o criou. Quando esse componente é removido, os timers pendentes são cancelados e suas funções nunca executam. Atualizar um componente no lugar, como um item de lista mantido pela chave, não os cancela. Para uma ação que precisa durar mais que o componente que a pediu, crie o timer num componente que continua na página e passe a função para baixo:

<!-- @include: ../../../.fragments/modules/web/lifecycle/timer-owner.md -->

Handlers DOM declarados com propriedades como `onClick` e `onInput` são executados com o owner, o limite de erros e o contexto de Suspense capturados durante a renderização do elemento. Os listeners, incluindo `bind:value` e `bind:checked`, são removidos quando o owner é descartado. Um evento pendente de um owner já descartado é ignorado. Assim, recursos criados sincronamente por um handler, como `deviceOrientation`, acompanham o ciclo de vida do componente sem limpeza manual.

```tyrus
import { deviceOrientation, getDeviceHeading, signal } from "tyrus:web";

const Compass = () => {
    const [heading, setHeading] = signal<f64>(getDeviceHeading());

    return (
        <button onClick={() => deviceOrientation((alpha) => setHeading(alpha))}>
            Start compass: {heading}
        </button>
    );
};
```

Os descartadores retornados por `broadcastSubscribe`, `createIntersectionObserver`, `createResizeObserver`, `createMutationObserver`, `onShortcut`, `deviceOrientation`, `deviceMotion`, `onVisibilityChange`, `onOnlineChange`, `onClickOutside`, `onHover` e `createInfiniteScroll` são registrados no escopo ativo. Cada descartador é idempotente e pode ser chamado antes do descarte do escopo; chamadas feitas sem um escopo ativo devem ser descartadas explicitamente pelo chamador.

`onOnlineChange` compartilha um listener `online` e um listener `offline` entre as assinaturas ativas. Seus callbacks são executados com o owner, o limite de erros e o contexto de Suspense capturados no momento da assinatura, portanto os recursos criados pelo callback são descartados com esse owner. Quando chamado sem um owner ativo, retorna um descartador manual e mantém a assinatura até que ele seja chamado.

```tyrus
import { isOnline, onOnlineChange, signal } from "tyrus:web";

const NetworkStatus = () => {
    const [online, setOnline] = signal<boolean>(isOnline());
    onOnlineChange((nextOnline: boolean): void => {
        setOnline(nextOnline);
    });

    return <p>Network: {online ? "Online" : "Offline"}</p>;
};
```

`createWebSocket` e `createWebSocketClient` fecham suas conexões quando o escopo ativo é descartado; suas funções de envio não fazem nada e callbacks atrasados são ignorados. `createWorker` e `createSharedWorker` encerram o worker ou fecham suas portas, desativam as funções de envio e ignoram mensagens atrasadas. `createWorkerPool` encerra todos os workers, inclusive os ocupados, e resolve as tarefas pendentes e em execução com `Err(WebError)` quando seu escopo é descartado. `runWorkerTask` encerra seu worker e resolve a Promise pendente com `Err(WebError)` no descarte do escopo; `createWorkerTaskQueue` resolve tarefas enfileiradas e ativas com `Err(WebError)` e interrompe o despacho. Tarefas de worker usam os códigos estáveis `ERR_WEB_WORKER_UNSUPPORTED`, `ERR_WEB_WORKER_CREATE_FAILED`, `ERR_WEB_WORKER_TASK_FAILED`, `ERR_WEB_WORKER_RESULT_SERIALIZE`, `ERR_WEB_WORKER_POOL_UNAVAILABLE` e `ERR_WEB_WORKER_DISPOSED`. `createBroadcastChannel` fecha o canal, desativa sua função de envio e ignora mensagens posteriores. Sem um escopo ativo, cabe ao chamador encerrar esses recursos.

Cada componente funcional renderizado por `tyrus:web` executa sob um escopo filho. Effects, recursos e callbacks de `onCleanup` criados durante a chamada do componente pertencem a esse escopo. Quando um ramo reativo como `Show` substitui o componente, seu escopo e seus effects internos são descartados antes da renderização da substituição.

`Show` e `Switch` descartam o ramo ativo sempre que sua condição muda e criam um escopo novo para o ramo selecionado. Selecionar depois um ramo que já foi exibido cria novas instâncias de componentes e executa novamente seus callbacks de montagem.

`requestAnimationFrame`, `requestIdleCallback`, `createEventSource`, `animateElement`, `createSpatialAudio` e `createA11yAnnouncer` também vinculam seus recursos do navegador ao escopo ativo. Callbacks de frame executados liberam seus registros de limpeza; o descarte cancela callbacks pendentes, fecha fluxos de eventos e contextos de áudio, cancela animações e desativa anúncios. A região compartilhada de acessibilidade só é removida quando foi criada pelo Tyrus e seu último announcer proprietário é descartado.

Mensagens de `createWebSocket`, `createWebSocketClient`, `createEventSource`, `createWorker`, `createSharedWorker`, `createBroadcastChannel`, `broadcastSubscribe` e callbacks de observers executam com o escopo, o limite de erro e o contexto de suspense que criaram o recurso. Escopos descartados ignoram mensagens posteriores, e limpezas registradas por um callback de mensagem pertencem a esse escopo.

## onCleanup

O `onCleanup` registra um callback de descarte que executa quando o escopo reativo circundante (como um `effect`) roda novamente ou quando o componente sai de tela.

### Assinatura

```tyrus
function onCleanup(fn: () => void): void
```

### Exemplo

```tyrus
import { clearInterval, effect, onCleanup, setInterval, signal } from "tyrus:web";

export const Ticker = () => {
    const [delay, setDelay] = signal<i32>(1000);
    const [ticks, setTicks] = signal<i32>(0);

    effect(() => {
        const intervalId = setInterval(() => setTicks((previous: i32) => previous + 1), delay);

        onCleanup(() => {
            clearInterval(intervalId);
        });
    });

    return (
        <p>
            {ticks} ticks
            <button onClick={() => setDelay(250)}>Faster</button>
        </p>
    );
};
```

## Ciclo de vida dos owners de componentes

Cada componente funcional renderizado pertence ao owner do ramo de DOM que o criou. Substituir ou remover um ramo de `<Show>`, `<Switch>` ou `<Dynamic>` descarta seus effects e callbacks de cleanup; selecioná-lo novamente cria um owner novo e um estado local novo para seus signals. Um `<For>` com chave mantém o owner e o estado local do componente de um item com a mesma chave enquanto atualiza suas props e seu índice; remover a chave descarta o owner. Listas sem chave tratam as posições como identidade dos itens e podem reutilizar o estado pela posição.
