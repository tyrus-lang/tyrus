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
    let [time, setTime] = signal<string>("Loading...");

    onMount(() => {
        const update = () => {
            setTime(new Date().toLocaleTimeString());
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
        <p>Window width: {width}px</p>
    );
};
```

## Temporizadores e Utilitários

O módulo `tyrus:web` exporta funções de temporizador e controle de página diretamente:

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `setInterval` | `(fn: () => void, ms: i32) => i32` | Executa repetidamente uma função com um intervalo fixo em milissegundos. |
| `clearInterval` | `(id: i32) => void` | Cancela uma repetição previamente iniciada por `setInterval`. |
| `setTimeout` | `(fn: () => void, ms: i32) => i32` | Agenda a execução de uma função após um atraso em milissegundos. |
| `clearTimeout` | `(id: i32) => void` | Cancela um timeout previamente agendado por `setTimeout`. |
| `setTitle` | `(title: string) => void` | Atualiza o título do documento no navegador (`document.title`). |
| `setMeta` | `(name: string, content: string) => void` | Define ou atualiza uma tag `<meta>` no `<head>` do documento. |
| `getStorageItem` | `(key: string) => string?` | Lê uma entrada do `localStorage` do navegador. |
| `setStorageItem` | `(key: string, value: string) => void` | Grava uma entrada no `localStorage` do navegador. |
| `removeStorageItem` | `(key: string) => void` | Remove uma entrada do `localStorage` do navegador. |
| `clearStorage` | `() => void` | Limpa todas as entradas do `localStorage` do navegador. |
| `getSessionItem` | `(key: string) => string?` | Lê uma entrada do `sessionStorage` do navegador. |
| `setSessionItem` | `(key: string, value: string) => void` | Grava uma entrada no `sessionStorage` do navegador. |
| `removeSessionItem` | `(key: string) => void` | Remove uma entrada do `sessionStorage` do navegador. |
| `clearSession` | `() => void` | Limpa todas as entradas do `sessionStorage` do navegador. |
| `getCookie` | `(name: string) => string?` | Lê o valor de um cookie a partir de `document.cookie`. |
| `setCookie` | `(name: string, value: string) => void` | Grava um cookie em `document.cookie`. |
| `removeCookie` | `(name: string) => void` | Remove um cookie definindo sua expiração no passado. |
| `clipboardWriteText` | `(text: string) => Promise<void>` | Escreve texto de forma assíncrona na área de transferência do sistema. |
| `clipboardReadText` | `() => Promise<string>` | Lê texto de forma assíncrona da área de transferência do sistema. |
| `requestAnimationFrame` | `(fn: () => void) => i32` | Enfileira um retorno de chamada antes da próxima repintura do navegador. |
| `cancelAnimationFrame` | `(id: i32) => void` | Cancela uma requisição de quadro de animação agendada anteriormente. |
| `performanceNow` | `() => f64` | Retorna um carimbo de data/hora de alta resolução em milissegundos. |
| `scrollTo` | `(x: i32, y: i32) => void` | Rola a janela até coordenadas específicas. |
| `scrollBy` | `(x: i32, y: i32) => void` | Desloca a rolagem da janela pela distância informada. |
| `isOnline` | `() => boolean` | Retorna true se o navegador possuir conectividade com a rede. |
| `vibrate` | `(durationMs: i32) => boolean` | Aciona vibração no dispositivo se o hardware for suportado. |
