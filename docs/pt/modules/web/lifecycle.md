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

Timers criados enquanto há um escopo reativo ativo são cancelados automaticamente quando esse escopo é descartado. Isso inclui timers criados dentro de `onMount` e `effect`; chamar `clearInterval` ou `clearTimeout` antes também remove o timer da lista de limpeza do escopo, e um timeout libera sua propriedade assim que é executado.

Handlers DOM declarados com propriedades como `onClick` e `onInput` são executados com o owner, o limite de erros e o contexto de Suspense capturados durante a renderização do elemento. Os listeners, incluindo `bind:value` e `bind:checked`, são removidos quando o owner é descartado. Um evento pendente de um owner já descartado é ignorado. Assim, recursos criados sincronamente por um handler, como `deviceOrientation`, acompanham o ciclo de vida do componente sem limpeza manual.

```tyrus
import { deviceOrientation, getDeviceHeading, signal } from "tyrus:web";

const Compass = () => {
    const [heading, setHeading] = signal<f64>(getDeviceHeading());

    return (
        <button onClick={() => deviceOrientation((alpha) => setHeading(alpha))}>
            Start compass: {heading()}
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

    return <p>Network: {online() ? "Online" : "Offline"}</p>;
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

### Dimensões Reativas da Janela

`windowSize()` e `windowScroll()` retornam pares de getters reativos `i32`. Eles assinam os eventos somente quando chamados dentro de um componente ativo ou de um owner criado por `createRoot`. Todos os chamadores ativos compartilham um único listener de `resize` e um de `scroll`, independentemente da quantidade de getters ou owners; descartar um owner remove somente suas assinaturas, e o listener do navegador é removido após o descarte do último assinante. Chamadas fora de um owner retornam a leitura atual sem instalar listeners globais. Medidas fracionárias do navegador são truncadas para corresponder à API `i32`.

```tyrus
import { windowScroll, windowSize } from "tyrus:web";

const ViewportInfo = () => {
    const [width, height] = windowSize();
    const [scrollX, scrollY] = windowScroll();

    return (
        <p>Viewport: {width()} x {height()}, scroll: {scrollX()}, {scrollY()}</p>
    );
};
```

O módulo `tyrus:web` exporta funções de temporizador e controle de página diretamente:

Os utilitários de metadados retornam valores das APIs disponíveis no navegador. Quando uma API não existe, dimensões de tela, memória, núcleos de CPU e métricas de rede desconhecidos usam zero; tipo de rede usa `unknown`; user agent e idioma usam string vazia; e a lista de idiomas usa lista vazia. Conectividade, visibilidade e foco do documento retornam `false`. `isLowPowerMode` atualmente usa a preferência de movimento reduzido como indicação e não detecta bateria nem o modo de energia do sistema operacional. `isWasmSupported` consulta o suporte a WebAssembly do runtime JavaScript.

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `setInterval` | `(fn: () => void, ms: i32) => i32` | Executa repetidamente uma função com um intervalo fixo em milissegundos. |
| `clearInterval` | `(id: i32) => void` | Cancela uma repetição previamente iniciada por `setInterval`. |
| `setTimeout` | `(fn: () => void, ms: i32) => i32` | Agenda a execução de uma função após um atraso em milissegundos. |
| `clearTimeout` | `(id: i32) => void` | Cancela um timeout previamente agendado por `setTimeout`. |
| `setTitle` | `(title: string) => void` | Atualiza o título do documento no navegador (`document.title`). |
| `setMeta` | `(name: string, content: string) => void` | Define ou atualiza uma tag `<meta>` no `<head>` do documento. |
| `getStorageItem` | `(key: string) => string?` | Lê uma entrada do `localStorage` do navegador; retorna ausência quando o acesso não está disponível ou é negado. |
| `setStorageItem` | `(key: string, value: string) => void` | Grava uma entrada no `localStorage` do navegador. |
| `removeStorageItem` | `(key: string) => void` | Remove uma entrada do `localStorage` do navegador. |
| `clearStorage` | `() => void` | Limpa todas as entradas do `localStorage` do navegador. |
| `getSessionItem` | `(key: string) => string?` | Lê uma entrada do `sessionStorage` do navegador. |
| `setSessionItem` | `(key: string, value: string) => void` | Grava uma entrada no `sessionStorage` do navegador. |
| `removeSessionItem` | `(key: string) => void` | Remove uma entrada do `sessionStorage` do navegador. |
| `clearSession` | `() => void` | Limpa todas as entradas do `sessionStorage` do navegador. |
| `getCookie` | `(name: string) => string?` | Lê nomes e valores de cookie codificados em percentuais em `document.cookie`; escapes de valor malformados retornam ausência. |
| `setCookie` | `(name: string, value: string) => void` | Grava um cookie em `document.cookie`. |
| `removeCookie` | `(name: string) => void` | Remove um cookie definindo sua expiração no passado. |
| `clipboardWriteText` | `(text: string) => Promise<Result<void, WebError>>` | Escreve texto de forma assíncrona na área de transferência do sistema e retorna erros estruturados do navegador. |
| `clipboardReadText` | `() => Promise<Result<string, WebError>>` | Lê texto de forma assíncrona da área de transferência do sistema e retorna erros estruturados do navegador. |
| `requestAnimationFrame` | `(fn: () => void) => i32` | Enfileira um retorno de chamada antes da próxima repintura do navegador. |
| `cancelAnimationFrame` | `(id: i32) => void` | Cancela uma requisição de quadro de animação agendada anteriormente. |
| `performanceNow` | `() => f64` | Retorna um carimbo de data/hora de alta resolução em milissegundos. |
| `scrollTo` | `(x: i32, y: i32) => void` | Rola a janela até coordenadas específicas. |
| `scrollBy` | `(x: i32, y: i32) => void` | Desloca a rolagem da janela pela distância informada. |
| `isOnline` | `() => boolean` | Retorna true se o navegador possuir conectividade com a rede. |
| `vibrate` | `(durationMs: i32) => boolean` | Aciona vibração no dispositivo se o hardware for suportado. |
| `prefersColorScheme` | `() => string` | Retorna `"dark"` ou `"light"` conforme a preferência de tema do sistema operacional. |
| `prefersReducedMotion` | `() => boolean` | Retorna true se o usuário configurou redução de efeitos visuais de movimento. |
| `setCssVariable` | `(name: string, value: string) => void` | Define o valor de uma variável CSS customizada no elemento raiz do documento. |
| `getCssVariable` | `(name: string) => string` | Lê o valor computado de uma variável CSS customizada. |
| `requestFullscreen` | `() => Promise<Result<void, WebError>>` | Solicita o modo de tela cheia e informa API indisponível, contexto inseguro, cancelamento ou falha do navegador. |
| `exitFullscreen` | `() => Promise<Result<void, WebError>>` | Encerra o modo de tela cheia e informa API indisponível ou falhas do navegador. |
| `isFullscreen` | `() => boolean` | Retorna true se o documento estiver atualmente em modo tela cheia. |
| `requestIdleCallback` | `(fn: () => void) => i32` | Agenda tarefa de baixa prioridade durante períodos ociosos da thread de UI. |
| `cancelIdleCallback` | `(id: i32) => void` | Cancela uma tarefa ociosa agendada previamente. |
| `speak` | `(text: string) => void` | Sintetiza voz a partir de texto via Web Speech Synthesis API. |
| `cancelSpeech` | `() => void` | Cancela qualquer reprodução de síntese de fala em andamento. |
| `share` | `(title: string, text: string, url: string) => Promise<Result<void, WebError>>` | Abre o compartilhamento nativo e retorna erros estruturados de suporte, contexto inseguro, cancelamento, permissão ou navegador. |
| `canShare` | `() => boolean` | Retorna true se o dispositivo suportar compartilhamento nativo. |
| `requestNotificationPermission` | `() => Promise<Result<string, WebError>>` | Solicita autorização ao usuário para exibir notificações do sistema e informa falhas do navegador com códigos estáveis. |
| `showNotification` | `(title: string, body: string) => void` | Exibe uma notificação nativa do sistema operacional. |
| `setAppBadge` | `(count: i32) => Promise<Result<void, WebError>>` | Define o indicador do ícone do aplicativo ou retorna erros estruturados de suporte, segurança e navegador. |
| `clearAppBadge` | `() => Promise<Result<void, WebError>>` | Limpa o indicador do ícone do aplicativo ou retorna erros estruturados de suporte, segurança e navegador. |
| `windowWidth` | `() => i32` | Retorna a largura interna da janela do navegador em pixels. |
| `windowHeight` | `() => i32` | Retorna a altura interna da janela do navegador em pixels. |
| `windowScrollX` | `() => i32` | Retorna a coordenada horizontal atual de rolagem da janela. |
| `windowScrollY` | `() => i32` | Retorna a coordenada vertical atual de rolagem da janela. |
| `getCurrentPosition` | `() => Promise<Result<GeoPosition, WebError>>` | Obtém a posição geográfica atual ou retorna um erro estruturado do navegador. |
| `getBattery` | `() => Promise<Result<BatteryInfo, WebError>>` | Retorna o status da bateria ou um erro estruturado de suporte/leitura. |
| `requestWakeLock` | `() => Promise<Result<boolean, WebError>>` | Solicita uma trava de tela e informa falhas de suporte, contexto inseguro, permissão ou cancelamento. |
| `releaseWakeLock` | `() => Promise<Result<void, WebError>>` | Libera uma trava de tela ativa e informa falhas na liberação. |
| `broadcastPost` | `(channel: string, message: string) => void` | Transmite uma mensagem para todas as abas no canal especificado. |
| `broadcastSubscribe` | `(channel: string, handler: (message: string) => void) => () => void` | Inscreve-se para mensagens em um canal de broadcast com descarte automático. |
| `registerServiceWorker` | `(scriptUrl: string) => Promise<Result<void, WebError>>` | Registra um Service Worker ou retorna um erro estruturado do navegador; o funcionamento offline depende da implementação do worker. |
| `unregisterServiceWorker` | `() => Promise<Result<boolean, WebError>>` | Remove o registro do Service Worker e informa falhas de consulta ou remoção. |
| `announce` | `(message: string) => void` | Injeta mensagem acessível em uma região viva ARIA. |
| `createIntersectionObserver` | `(selector: string, callback: (isIntersecting: boolean) => void) => () => void` | Monitora a visibilidade de um elemento no viewport. |
| `createResizeObserver` | `(selector: string, callback: (width: i32, height: i32) => void) => () => void` | Monitora alterações dimensionais de um elemento na tela. |
| `getScreenInfo` | `() => ScreenInfo` | Retorna dimensões físicas da tela e profundidade de cor. |
| `getNetworkInfo` | `() => NetworkInfo` | Retorna velocidade da conexão, tipo efetivo e métricas de rede. |
| `getUserAgent` | `() => string` | Retorna a identificação do user agent do navegador. |
| `getLanguage` | `() => string` | Retorna o idioma preferencial configurado no navegador. |
| `isDocumentVisible` | `() => boolean` | Retorna verdadeiro se o documento da página estiver visível. |
| `isDocumentFocused` | `() => boolean` | Retorna verdadeiro se o documento possui o foco da janela. |
| `historyBack` | `() => void` | Volta um passo no histórico de navegação da sessão. |
| `historyForward` | `() => void` | Avança um passo no histórico de navegação da sessão. |
| `historyGo` | `(delta: i32) => void` | Move passos relativos no histórico da sessão do navegador. |
| `reloadPage` | `() => void` | Recarrega a página atual no navegador. |
| `focus` | `(selector: string) => void` | Aplica foco ao primeiro elemento correspondente ao seletor CSS. |
| `blur` | `(selector: string) => void` | Remove foco do primeiro elemento correspondente ao seletor CSS. |
| `downloadFile` | `(filename: string, content: string, mimeType?: string) => void` | Dispara download virtual de conteúdo gerado no cliente. |
| `printPage` | `() => void` | Abre a caixa de diálogo de impressão nativa do navegador. |
| `beep` | `(freq?: f64, durationMs?: f64) => void` | Sintetiza um sinal sonoro usando a Web Audio API. |
| `onShortcut` | `(keyCombo: string, handler: () => void) => () => void` | Registra um atalho de teclado global com descarte automático. |
| `idbSet` | `(key: string, value: string) => Promise<Result<boolean, WebError>>` | Armazena um par de strings na loja compartilhada `tyrus_storage_db/keyval` e retorna erros estruturados em caso de falha. |
| `idbGet` | `(key: string) => Promise<Result<string, WebError>>` | Recupera um valor da loja compartilhada `tyrus_storage_db/keyval`; uma chave ausente resulta em uma string vazia. |
| `idbDelete` | `(key: string) => Promise<Result<boolean, WebError>>` | Remove uma entrada da loja compartilhada `tyrus_storage_db/keyval` e retorna erros estruturados em caso de falha. |
| `idbClear` | `() => Promise<Result<boolean, WebError>>` | Limpa a loja compartilhada `tyrus_storage_db/keyval` e retorna erros estruturados em caso de falha. |
| `watchPosition` | `(callback: (pos: GeoPosition) => void) => i32` | Monitora continuamente a posicao geografica do dispositivo. |
| `clearWatch` | `(watchId: i32) => void` | Cancela o monitoramento de posicao geografica. |
| `createWebSocket` | `(url: string, onMessage: (msg: string) => void) => (data: string) => void` | Abre uma conexao WebSocket e retorna a funcao para envio de dados. |
| `createEventSource` | `(url: string, onMessage: (msg: string) => void) => () => void` | Estabelece conexao Server-Sent Events (SSE) e retorna rotina de fechamento. |
| `createWorker` | `(scriptUrl: string, onMessage: (msg: string) => void) => (data: string) => void` | Cria uma thread dedicada de Web Worker e retorna a funcao postMessage. |
| `createMutationObserver` | `(selector: string, callback: () => void) => () => void` | Observa mutacoes na arvore DOM no seletor e retorna funcao de limpeza. |
| `getUserMedia` | `(video: boolean, audio: boolean) => Promise<Result<boolean, WebError>>` | Solicita permissão para câmera e microfone, encerra todas as tracks obtidas e retorna erros estruturados de suporte, segurança, permissão, cancelamento e solicitação. |
| `getDisplayMedia` | `() => Promise<Result<boolean, WebError>>` | Solicita uma superfície de tela ao usuário, encerra todas as tracks obtidas e retorna erros estruturados de suporte, segurança, permissão, cancelamento e solicitação. |
| `cachePut` | `(cacheName: string, url: string, content: string) => Promise<Result<boolean, WebError>>` | Armazena texto no Cache Storage e retorna erros estruturados de suporte, segurança e gravação. |
| `cacheMatch` | `(cacheName: string, url: string) => Promise<Result<string, WebError>>` | Lê texto do Cache Storage; uma entrada ausente é resolvida como string vazia e falhas do navegador são estruturadas. |
| `cacheDelete` | `(cacheName: string, url: string) => Promise<Result<boolean, WebError>>` | Remove uma entrada do Cache Storage; uma entrada ausente resolve como `false` e falhas do navegador são estruturadas. |
| `createContext` | `<T>(defaultValue: T) => [() => T, (value: T) => void]` | Cria um getter e setter reativos para um valor, com base em um signal. Não fornece provedores e consumidores associados à árvore de componentes. |
| `createStore` | `<T>(initialValue: T) => [T, (value: T) => void]` | Cria um proxy reativo para objeto ou array. Leituras aninhadas são rastreadas, e mutações aninhadas notificam as computações ativas; o setter aplica uma atualização superficial. |
| `windowSize` | `() => [() => i32, () => i32]` | Retorna leitores reativos para innerWidth e innerHeight da janela. |
| `windowScroll` | `() => [() => i32, () => i32]` | Retorna leitores reativos para scrollX e scrollY da janela. |
| `inViewport` | `(selector: string) => () => boolean` | Retorna sinal reativo indicando se o elemento esta visivel no viewport. |
| `scrollIntoView` | `(selector: string, smooth?: boolean) => void` | Rola o elemento correspondente para dentro da area visivel. |
| `cryptoRandomUUID` | `() => string` | Gera um identificador UUID v4 criptograficamente seguro. |
| `queryPermission` | `(name: string) => Promise<Result<string, WebError>>` | Consulta uma permissão do navegador e diferencia o estado da permissão de APIs indisponíveis e falhas na consulta. |
| `deviceOrientation` | `(callback: (alpha: f64, beta: f64, gamma: f64) => void) => () => void` | Monitora orientacao do dispositivo com descarte automatico. |
| `deviceMotion` | `(callback: (accelX: f64, accelY: f64, accelZ: f64) => void) => () => void` | Monitora telemetria de aceleracao do dispositivo. |
| `getSearchParam` | `(name: string) => string?` | Le um parametro da query string da URL atual. |
| `setSearchParam` | `(name: string, value: string) => void` | Atualiza um parametro da URL sem recarregar a pagina. |
| `getHash` | `() => string` | Retorna o fragmento hash atual da URL. |
| `setHash` | `(hash: string) => void` | Atualiza o fragmento hash da URL. |
| `measureText` | `(text: string, font: string) => f64` | Mede a largura do texto em pixels via contexto de renderizacao canvas. |
| `createSignal` | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Alias canonico para criacao de sinal de estado. |
| `createEffect` | `(fn: () => void) => void` | Alias canonico para execucao de efeito reativo. |
| `createMemo` | `<T>(fn: () => T) => Signal<T>` | Alias canonico para sinal computado derivado. |
| `fetchText` | `(url: string, signal?: unknown) => Promise<Result<string, WebError>>` | Executa requisicao HTTP GET e retorna o texto ou um erro estruturado. |
| `putJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Executa requisicao HTTP PUT com payload JSON. |
| `patchJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Executa requisicao HTTP PATCH com payload JSON. |
| `deleteJson` | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Executa requisicao HTTP DELETE e analisa a resposta JSON. |
| `base64Encode` | `(raw: string) => string` | Codifica os bytes UTF-8 de uma string em Base64; retorna string vazia se a codificação não estiver disponível ou falhar. |
| `base64Decode` | `(encoded: string) => string` | Decodifica bytes Base64 como UTF-8; retorna string vazia para entrada inválida ou APIs de decodificação indisponíveis. |
| `encodeUri` | `(str: string) => string` | Codifica componente de URI substituindo caracteres especiais por escapes hex. |
| `decodeUri` | `(str: string) => string` | Decodifica componente de URI de volta para string legivel. |
| `createBlobUrl` | `(content: string, mimeType?: string) => string` | Cria uma URL de blob exclusiva representando o conteudo fornecido. |
| `revokeBlobUrl` | `(url: string) => void` | Libera uma URL de blob existente criada no navegador. |
| `onVisibilityChange` | `(callback: (visible: boolean) => void) => () => void` | Monitora mudancas no estado de visibilidade da pagina com limpeza. |
| `onOnlineChange` | `(callback: (online: boolean) => void) => () => void` | Monitora mudancas de conectividade de rede com descarte automatico. |
| `canvasToDataUrl` | `(selector: string, mimeType?: string) => string` | Exporta conteudo de elemento canvas como data URL base64. |
| `getSelectionText` | `() => string` | Retorna o texto atualmente selecionado pelo usuario no documento. |
| `clearSelection` | `() => void` | Remove a selecao de texto ativa na janela do navegador. |
| `resetForm` | `(selector: string) => void` | Restaura valores padrao de formulario correspondente ao seletor. |
| `getHardwareConcurrency` | `() => i32` | Retorna o numero de nucleos logicos do processador disponiveis no navegador. |
| `getDeviceMemory` | `() => f64` | Retorna a quantidade aproximada de memoria RAM em gigabytes. |
| `supportsCss` | `(property: string, value: string) => boolean` | Valida se o motor CSS suporta o par de propriedade e valor. |
| `getStorageEstimate` | `() => Promise<Result<StorageEstimate, WebError>>` | Consulta cota e uso via StorageManager e informa navegadores sem suporte, contextos inseguros e falhas da operação por meio de `WebError`. |
| `isStoragePersisted` | `() => Promise<Result<boolean, WebError>>` | Verifica se o armazenamento persistente foi concedido ao site. |
| `requestStoragePersistence` | `() => Promise<Result<boolean, WebError>>` | Solicita persistencia permanente de dados contra descarte automatico. |
| `getElementRect` | `(selector: string) => DomRect` | Obtem coordenadas geometricas e dimensoes do elemento via getBoundingClientRect. |
| `animateElement` | `(selector: string, keyframesJson: string, optionsJson?: string) => () => void` | Executa animacoes aceleradas por hardware com rotina de cancelamento. |
| `getSpeechVoices` | `() => string[]` | Lista nomes de perfis de voz suportados pela sintese vocal do navegador. |
| `getScreenOrientation` | `() => string` | Retorna o tipo de orientacao da tela (por exemplo landscape-primary). |
| `lockScreenOrientation` | `(orientation: string) => Promise<Result<boolean, WebError>>` | Bloqueia a orientação da tela ou retorna um erro estruturado para API sem suporte, contexto inseguro, orientação inválida ou contexto de navegação não elegível. |
| `unlockScreenOrientation` | `() => void` | Libera bloqueios de orientacao da tela. |
| `copyToClipboard` | `(text: string) => Promise<Result<boolean, WebError>>` | Grava texto na área de transferência via Async Clipboard API e retorna sucesso ou falha estruturados. |
| `readFromClipboard` | `() => Promise<Result<string, WebError>>` | Lê texto da área de transferência via Async Clipboard API e retorna sucesso ou falha estruturados. |
| `watch` | `<T>(accessor: () => T, callback: (current: T, prev: T) => void) => () => void` | Observa uma computacao reativa e dispara um callback com valores anterior e atual. |
| `createPrevious` | `<T>(accessor: () => T) => () => T?` | Cria um acessor reativo que retorna o valor anterior de um sinal ou computacao. |

As operações de Storage Manager e o bloqueio da orientação da tela diferenciam APIs sem suporte, contextos inseguros e falhas do navegador com valores estáveis em `WebError.code`: `ERR_WEB_STORAGE_SECURE_CONTEXT`, `ERR_WEB_STORAGE_ESTIMATE_UNSUPPORTED`, `ERR_WEB_STORAGE_ESTIMATE_FAILED`, `ERR_WEB_STORAGE_PERSISTENCE_UNSUPPORTED`, `ERR_WEB_STORAGE_PERSISTENCE_STATUS_FAILED`, `ERR_WEB_STORAGE_PERSISTENCE_REQUEST_FAILED`, `ERR_WEB_ORIENTATION_SECURE_CONTEXT`, `ERR_WEB_ORIENTATION_UNSUPPORTED`, `ERR_WEB_ORIENTATION_NOT_ALLOWED`, `ERR_WEB_ORIENTATION_INVALID` e `ERR_WEB_ORIENTATION_LOCK_FAILED`. `requestStoragePersistence()` retorna `Ok(false)` quando o navegador recusa a persistência; o bloqueio da orientação deve ocorrer em um contexto de navegação elegível e pode exigir gesto do usuário ou tela cheia. `createScreenOrientationLock` segue o mesmo contrato de resultado de `lockScreenOrientation`.
| `addClass` | `(selector: string, className: string) => void` | Adiciona uma classe CSS ao elemento correspondente ao seletor. |
| `removeClass` | `(selector: string, className: string) => void` | Remove uma classe CSS do elemento correspondente ao seletor. |
| `toggleClass` | `(selector: string, className: string) => boolean` | Alterna uma classe CSS no elemento correspondente ao seletor e retorna sua presenca. |
| `hasClass` | `(selector: string, className: string) => boolean` | Verifica se o elemento correspondente ao seletor contem uma determinada classe. |
| `getElementText` | `(selector: string) => string` | Retorna o textContent do primeiro elemento correspondente ao seletor. |
| `setElementText` | `(selector: string, text: string) => void` | Atualiza o textContent do primeiro elemento correspondente ao seletor. |
| `getElementValue` | `(selector: string) => string` | Le o valor atual de input ou textarea do elemento correspondente ao seletor. |
| `setElementValue` | `(selector: string, value: string) => void` | Atualiza o valor atual de input ou textarea do elemento correspondente ao seletor. |
| `getElementAttribute` | `(selector: string, name: string) => string?` | Le o valor do atributo de um elemento correspondente ao seletor. |
| `setElementAttribute` | `(selector: string, name: string, value: string) => void` | Define o valor do atributo de um elemento correspondente ao seletor. |
| `removeElementAttribute` | `(selector: string, name: string) => void` | Remove o atributo de um elemento correspondente ao seletor. |
| `hasElementAttribute` | `(selector: string, name: string) => boolean` | Verifica se um elemento correspondente ao seletor possui o atributo especificado. |
| `getFormData` | `(selector: string) => string` | Retorna entradas como JSON, preservando nomes repetidos como arrays e arquivos como objetos de metadados. |
| `serializeForm` | `(selector: string) => string` | Serializa campos para query string e preserva nomes repetidos. |
| `playTone` | `(freq: f64, durationMs: f64, typeName?: string) => void` | Sintetiza um tom de áudio pelo analisador Web Audio compartilhado e pela saída de áudio. |
| `performanceMark` | `(markName: string) => void` | Cria uma marca temporal na linha do tempo de desempenho do navegador. |
| `performanceMeasure` | `(measureName: string, startMark?: string, endMark?: string) => f64` | Mede a duracao decorrida entre marcas de desempenho em milissegundos. |
| `clearPerformanceMarks` | `(name?: string) => void` | Limpa marcas de desempenho armazenadas da memoria do navegador. |
| `clearPerformanceMeasures` | `(name?: string) => void` | Limpa medicoes de desempenho armazenadas da memoria do navegador. |
| `calculateVirtualWindow` | `(totalItems: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32, overscan?: i32) => VirtualWindow` | Limita as entradas a inteiros válidos, mantém o intervalo visível dentro da quantidade de itens mesmo quando scrollTop excede o conteúdo e limita as métricas em pixels a i32::MAX. |
| `buildUrl` | `(base: string, paramsJson: string) => string` | Formata uma string de URL com parametros de consulta de busca serializados. |
| `matchRoute` | `(pattern: string, path: string) => string?` | Compara um padrão de rota com um caminho e retorna os parâmetros como JSON; escapes percentuais malformados não correspondem à rota. |
| `setElementStyle` | `(selector: string, property: string, value: string) => void` | Modifica diretamente propriedade de estilo CSS inline no elemento correspondente. |
| `getElementStyle` | `(selector: string, property: string) => string` | Obtem valor computado de propriedade de estilo CSS do elemento correspondente. |
| `insertHtml` | `(selector: string, position: string, html: string) => void` | Insere marcacao HTML adjacente ao elemento correspondente ao seletor. |
| `removeElement` | `(selector: string) => void` | Remove o elemento correspondente ao seletor da arvore DOM. |
| `cryptoDigest` | `(algorithm: string, data: string) => Promise<Result<string, WebError>>` | Calcula um digest criptográfico em hexadecimal via Web Crypto API; contextos sem suporte e falhas retornam erros estruturados. |
| `cryptoRandomBytes` | `(length: i32) => string` | Gera bytes aleatorios criptograficamente seguros em string hexadecimal. |
| `formatNumber` | `(value: f64, locale?: string, currency?: string) => string` | Formata valor numerico com regras de internacionalizacao via Intl.NumberFormat. |
| `formatDateTime` | `(epochMs: f64, locale?: string, dateStyle?: string) => string` | Formata timestamp em representacao localizada de data e hora. |
| `formatRelativeTime` | `(value: f64, unit: string, locale?: string) => string` | Formata diferenca de tempo relativo usando Intl.RelativeTimeFormat. |
| `getDevicePixelRatio` | `() => f64` | Retorna multiplicador de resolucao de proporcao de pixel do dispositivo. |
| `isTouchDevice` | `() => boolean` | Detecta se o dispositivo suporta interacoes de toque em tela. |
| `idbGetAllKeys` | `() => Promise<Result<string[], WebError>>` | Recupera todas as chaves da loja compartilhada `tyrus_storage_db/keyval` ou retorna um erro estruturado. |
| `idbCount` | `() => Promise<Result<i32, WebError>>` | Conta os registros na loja compartilhada `tyrus_storage_db/keyval` ou retorna um erro estruturado. |
| `compressString` | `(data: string, format?: string) => Promise<Result<string, WebError>>` | Comprime texto com CompressionStream e retorna base64; APIs e formatos sem suporte e falhas retornam erros estruturados. |
| `decompressString` | `(base64Data: string, format?: string) => Promise<Result<string, WebError>>` | Descomprime texto base64 com DecompressionStream; dados inválidos, APIs ou formatos sem suporte e falhas retornam erros estruturados. |
| `requestPointerLock` | `(selector: string) => Promise<Result<boolean, WebError>>` | Solicita o bloqueio de captura do ponteiro; API sem suporte, seletor inválido, elemento ausente ou falta de ativação do usuário retornam erros estruturados. |
| `exitPointerLock` | `() => void` | Libera bloqueio de captura de ponteiro ativo. |
| `isPointerLocked` | `() => boolean` | Verifica se o bloqueio de ponteiro esta ativo em algum elemento. |
| `getGamepadCount` | `() => i32` | Retorna contagem de gamepads fisicos atualmente conectados. |
| `scrollToElement` | `(selector: string, behavior?: string) => void` | Rola a viewport para trazer o elemento correspondente a visao. |
| `encodeUriComponent` | `(val: string) => string` | Codifica um componente de URI escapando todos os delimitadores nao alfanumericos. |
| `decodeUriComponent` | `(val: string) => string` | Decodifica um componente de URI previamente codificado de volta aos caracteres originais. |
| `getReferrer` | `() => string` | Retorna a URL do documento de origem que direcionou a pagina atual. |
| `sleep` | `(ms: i32) => Promise<void>` | Pausa a execucao assincrona pela quantidade especificada de milissegundos. |
| `playAudio` | `(url: string) => Promise<Result<void, WebError>>` | Reproduz um recurso de áudio diretamente de uma URL via API de Áudio HTML; suporte ausente, autoplay negado, URLs inválidas e falhas de reprodução retornam erros estruturados. `stopAllAudio` e o descarte do owner encerram a reprodução iniciada por essa função. |
| `scrollToTop` | `() => void` | Rola suavemente a janela ate o topo absoluto (scrollY: 0). |
| `scrollToBottom` | `() => void` | Rola suavemente a janela ate o final do corpo do documento. |
| `setDocumentFavicon` | `(url: string) => void` | Atualiza ou cria o link do icone (favicon) no cabecalho da pagina. |
| `getConnectionEffectiveType` | `() => string` | Retorna a velocidade efetiva da conexao de rede (como 4g, 3g, 2g). |
| `getConnectionSaveData` | `() => boolean` | Verifica se o usuario ativou o modo de economia de dados na conexao de rede. |
| `isWebGlSupported` | `() => boolean` | Verifica se o ambiente do navegador suporta renderizacao WebGL por hardware. |
| `isWebGpuSupported` | `() => boolean` | Verifica se o mecanismo do navegador suporta graficos WebGPU de ultima geracao. |
| `isWasmSupported` | `() => boolean` | Verifica se a execucao de WebAssembly e suportada nativamente pelo runtime. |
| `isServiceWorkerSupported` | `() => boolean` | Verifica se Service Workers em segundo plano e recursos PWA estao disponiveis. |
| `isWebAudioSupported` | `() => boolean` | Verifica se o contexto da Web Audio API e suportado. |
| `isIndexedDbSupported` | `() => boolean` | Verifica se o sistema de banco de dados do cliente IndexedDB esta disponivel. |
| `isLocalStorageSupported` | `() => boolean` | Verifica se o localStorage persistente esta acessivel sem restricoes de seguranca. |
| `isSessionStorageSupported` | `() => boolean` | Verifica se o sessionStorage vinculado a aba esta acessivel. |
| `isNotificationsSupported` | `() => boolean` | Verifica se notificacoes push desktop e mobile sao suportadas. |
| `isGeolocationSupported` | `() => boolean` | Verifica se os sensores de posicionamento geografico do dispositivo estao disponiveis. |
| `onClickOutside` | `(selector: string, handler: () => void) => () => void` | Ouve cliques fora do elemento correspondente retornando funcao de limpeza. |
| `onHover` | `(selector: string, onEnter: () => void, onLeave: () => void) => () => void` | Ouve eventos de entrada e saida de mouse no elemento correspondente. |
| `createInfiniteScroll` | `(selector: string, onLoadMore: () => void, distance?: i32) => () => void` | Observa a rolagem do conteiner para disparar paginacao automatica de conteudo. |
| `escapeHtml` | `(raw: string) => string` | Escapa caracteres especiais HTML para prevenir ataques de injecao XSS. |
| `unescapeHtml` | `(escaped: string) => string` | Decodifica uma passagem das entidades `amp`, `lt`, `gt`, `quot` e `#039` para texto. |
| `stripHtml` | `(html: string) => string` | Remove todas as tags HTML retornando conteudo em texto simples limpo. |
| `truncate` | `(text: string, maxLength: i32, suffix?: string) => string` | Trunca o texto para no máximo `maxLength` unidades UTF-16, incluindo o sufixo. |
| `slugify` | `(text: string) => string` | Converte texto em slug minúsculo para URL e remove diacríticos latinos comuns. |
| `hexToRgb` | `(hex: string) => string` | Converte uma cor hexadecimal válida de três ou seis dígitos para CSS `rgb`; entrada inválida retorna preto. |
| `rgbToHex` | `(r: i32, g: i32, b: i32) => string` | Converte componentes inteiros vermelho, verde e azul em codigo hexadecimal. |
| `isDarkColor` | `(hex: string) => boolean` | Calcula a luminância percebida de uma cor hexadecimal válida de três ou seis dígitos; entrada inválida retorna `false`. |
| `adjustBrightness` | `(hex: string, percent: i32) => string` | Ajusta o brilho de uma cor hexadecimal válida de três ou seis dígitos; entrada inválida retorna preto. |
| `downloadBlob` | `(content: string, filename: string, mimeType?: string) => void` | Dispara download de arquivo no navegador do cliente a partir de texto. |
| `setElementStyles` | `(selector: string, stylesJson: string) => void` | Aplica multiplos estilos CSS de uma vez no elemento via dicionario JSON. |
| `getElementScroll` | `(selector: string) => string` | Retorna posicoes de rolagem do conteiner como JSON com coordenadas x e y. |
| `setElementScroll` | `(selector: string, x: i32, y: i32, behavior?: string) => void` | Rola um elemento conteiner especifico ate as coordenadas informadas. |
| `isPictureInPictureSupported` | `() => boolean` | Verifica se o modo Picture-in-Picture de video e suportado pelo navegador. |
| `isPictureInPictureActive` | `() => boolean` | Verifica se algum elemento de video esta em modo Picture-in-Picture. |
| `copyElementText` | `(selector: string) => Promise<Result<boolean, WebError>>` | Le o conteudo textual do elemento e copia para a area de transferencia; falhas de seletor, suporte, seguranca, permissao e navegador sao retornadas como `WebError`. |
| `stopAllAudio` | `() => void` | Pausa os elementos de áudio da página e encerra os osciladores sintetizados e os recursos de áudio iniciados por `tyrus:web`. |
| `createSpring` | `(initial: f64, stiffness?: f64, damping?: f64) => [f64, (target: f64) => void]` | Cria uma mola fisica reativa que rastreia um valor numerico alvo. |
| `createTween` | `(initial: f64, durationMs?: f64, easing?: string) => [f64, (target: f64) => void]` | Cria um sinal de interpolacao numerica suave com transicao configuravel. |
| `createDraggable` | `(selector: string, onDrag: (x: f64, y: f64) => void) => () => void` | Vincula listeners de arrasto com ponteiro e emite deltas relativos. |
| `createSwipe` | `(selector: string, threshold: f64, onSwipe: (direction: string) => void) => () => void` | Detecta gestos de deslize por toque emitindo direcao esquerda, direita, cima ou baixo. |
| `createFocusTrap` | `(selector: string) => () => void` | Restringe navegacao por Tab dentro de conteiner modal com restauracao automatica. |
| `createFloating` | `(refSelector: string, floatSelector: string, placement?: string) => void` | Posiciona menu suspenso ou tooltip flutuante com deteccao de colisao. |
| `lockScroll` | `() => void` | Bloqueia rolagem do corpo do documento compensando a largura da barra de rolagem. |
| `unlockScroll` | `() => void` | Restaura a rolagem do corpo do documento e o espacamento original. |
| `measureElement` | `(selector: string) => string` | Retorna dimensoes do retangulo delimitador do elemento como JSON. |
| `getAudioFrequencyData` | `(fftSize?: i32) => string` | Retorna as primeiras 16 faixas de frequência do analisador Web Audio como JSON; lê um medidor de microfone ativo ou, caso contrário, o analisador de áudio sintetizado compartilhado. O tamanho solicitado é normalizado para uma potência de dois suportada entre 32 e 2048; estados inválidos ou sem analisador retornam `[]`. |
| `getNetworkType` | `() => string` | Retorna o tipo de conexao de rede ativa (wifi, cellular, ethernet, unknown). |
| `createHistoryState` | `(key: string, value: string) => void` | Atualiza ou armazena par chave-valor diretamente no estado do historico. |
| `createPinchZoom` | `(selector: string, onScale: (scale: f64) => void) => () => void` | Detecta gestos de pinca multitoque e informa o fator de escala relativo. |
| `createHotkeys` | `(combo: string, handler: () => void) => () => void` | Registra combinacao de atalho de teclado global com funcao de limpeza. |
| `createFps` | `(onFps: (fps: i32) => void) => () => void` | Mede a taxa de quadros de renderizacao e reporta FPS a cada segundo. |
| `createIdleTimer` | `(timeoutMs: i32, onIdle: () => void, onActive?: () => void) => () => void` | Aciona callback de inatividade apos duracao especificada sem interacao. |
| `createLongPress` | `(selector: string, delayMs: i32, onLongPress: () => void) => () => void` | Detecta gesto de toque ou clique sustentado no elemento alvo. |
| `createPageLeave` | `(onLeave: () => void) => () => void` | Aciona callback quando o cursor sai pelo limite superior do documento. |
| `createSound` | `(freq: f64, durationMs: f64, waveType?: string) => void` | Sintetiza tom de oscilador de audio personalizado com frequencia e onda configuraveis. |
| `isPrerender` | `() => boolean` | Verifica se o documento esta sendo executado em modo de pre-renderizacao. |
| `getPreferredLanguages` | `() => string[]` | Retorna lista de idiomas preferidos do usuario em ordem de prioridade. |
| `createSignalHistory` | `<T>(initial: T, capacity?: i32) => [T, (val: T) => void, () => void, () => void, () => boolean, () => boolean]` | Fornece rastreamento de estado com historico nativo de desfazer e refazer para sinais. |
| `createTilt` | `(selector: string, maxAngle?: f64) => () => void` | Aplica efeito paralaxe de inclinacao 3D interativo no mouse com redefinicao suave. |
| `createRipple` | `(selector: string, color?: string) => () => void` | Dispara efeito visual de ondulacao dinamica no exato ponto de contato do ponteiro. |
| `createAudioOscillator` | `(freq: f64, waveType?: string) => (newFreq: f64) => void` | Gera onda de audio sintetizada continua com controle de frequencia em tempo real. |
| `prefetchOnHover` | `(selector: string, url: string, delayMs?: i32) => () => void` | Pre-carrega preditivamente recursos de links ao passar o mouse para zerar latencia. |
| `createInteractionTelemetry` | `(componentName: string, onSample: (metricJson: string) => void) => () => void` | Coleta telemetria de interacao de usuarios reais e latencia de cliques. |
| `createCanvasRecorder` | `(canvasSelector: string, mimeType?: string) => (action: string) => Promise<Result<string, WebError>>` | Grava animação de canvas HTML5 em fluxo de vídeo, retorna uma URL blob de download e informa falhas de configuração, estado, gravação e codificação. O owner encerra as tracks ativas ao ser descartado. |
| `createAdaptiveRate` | `(baseIntervalMs: i32, onTick: () => void) => () => void` | Usa 2,5 vezes o intervalo base quando a bateria está abaixo de 20% e não está carregando; o descarte cancela o trabalho pendente, inclusive uma consulta de bateria em andamento. |
| `isLowPowerMode` | `() => boolean` | Usa a preferência de movimento reduzido como indicação; não detecta bateria nem modo de energia do sistema operacional. |
| `cryptoHmacSha256` | `(key: string, message: string) => Promise<Result<string, WebError>>` | Gera uma assinatura HMAC SHA-256 em hexadecimal via Web Crypto API; contextos sem suporte e falhas de assinatura retornam erros estruturados. |
| `secureErase` | `(selector: string) => void` | Limpa e zera entradas sensiveis de formularios e senhas da memoria e arvore DOM. |
| `computeMetrics` | `(numbersJson: string) => string` | Calcula métricas estatísticas (média, desvio padrão, mínimo, máximo, mediana, p95, p99) em JSON, ignora valores não finitos e usa percentis pelo método nearest-rank. Entradas inválidas ou vazias retornam `{}`. |
| `createSyncedStore` | `(key: string, initialJson: string, onSync: (data: string) => void) => (data: string) => void` | Inicializa com o valor persistido ou `initialJson`, sincroniza atualizações via BroadcastChannel com o evento `storage` como alternativa e libera os listeners e canais associados ao owner no descarte. |
| `serializeSignalSnapshot` | `() => string` | Serializa o estado de todos os sinais reativos registrados em string JSON portatil. |
| `restoreSignalSnapshot` | `(snapshotJson: string) => void` | Restaura valores de sinais reativos a partir de snapshot JSON anterior de modo atomico. |
| `createScrollProgress` | `(onProgress: (percent: f64) => void, selector?: string) => () => void` | Calcula continuamente o percentual de rolagem para barras e indicadores de leitura. |
| `createMachine` | `(configJson: string) => (event: string) => string` | Cria maquina de estados finitos declarativa com sinais e transicoes. |
| `createForm` | `(initialValuesJson: string) => (action: string, payload?: string) => string` | Controlador de formulário reativo com valores seguros, erros, campos tocados, validade, reset e estado de envio. |
| `createFieldValidator` | `(ruleName: string, param?: string) => (val: string) => string` | Regra de validacao componivel que retorna mensagem de erro ou string vazia. |
| `createSortableList` | `(containerSelector: string, onReorder: (from: i32, to: i32) => void) => () => void` | Reordenacao de lista por arrastar e soltar com callback de novos indices e limpeza. |
| `createKeyframeAnimation` | `(selector: string, keyframesJson: string, optionsJson?: string) => (cmd: string) => void` | Controlador de reproducao Web Animations API (WAAPI) com play, pause, reverse e cancel. |
| `createPanZoom` | `(containerSelector: string, optionsJson?: string) => () => void` | Tela interativa de movimentacao e zoom com arrasto de ponteiro e roda do mouse. |
| `createPeerConnection` | `(configJson: string, onIceCandidate: (c: string) => void, onTrack: (t: string) => void) => (action: string, payload?: string) => Promise<Result<string, WebError>>` | Conexão WebRTC para ofertas, respostas, descrições remotas, candidatos ICE e fechamento; configuração inválida, API indisponível, ação inválida e falhas de negociação retornam erros estruturados. |
| `getDeviceHeading` | `() => f64` | Retorna o rumo magnético mais recente da bússola em graus de 0.0 a 360.0. Quando chamado sob um owner ativo, compartilha um listener de orientação e o remove quando o último owner é descartado; fora de um owner, retorna a leitura atual sem assinar o evento. |
| `calculateGeoDistance` | `(lat1: f64, lon1: f64, lat2: f64, lon2: f64) => f64` | Calcula distancia geodesica entre duas coordenadas em metros pela formula de Haversine. |
| `createFileDropZone` | `(selector: string, onFiles: (manifestJson: string) => void) => () => void` | Zona de soltar arquivos extraindo nomes, tamanhos e tipos MIME. |
| `clipboardWriteBlob` | `(blobData: string, mimeType: string) => Promise<Result<boolean, WebError>>` | Escreve midia rica ou imagens diretamente na area de transferencia via Async Clipboard API; navegadores sem suporte e falhas de escrita sao retornados como `WebError`. |
| `takePhoto` | `(videoSelector: string) => string` | Captura instantanea de quadro de elemento de video de webcam para PNG data URL. |
| `getAudioInputVolume` | `(meterId: string) => f64` | Retorna a última amostra RMS do medidor de entrada ativo correspondente, entre 0.0 e 1.0; retorna zero antes da primeira amostra ou sem medidor correspondente. |
| `createAudioInputMeter` | `(meterId: string, onVolume: (volume: f64) => void, onError?: (errorName: string) => void) => () => void` | Solicita acesso ao microfone, informa amostras RMS normalizadas e retorna um descarte que encerra as faixas, o loop de animação e o AudioContext; informa nomes de erros do navegador, incluindo `NotSupportedError`, e deve ser chamado por um gesto do usuário em contexto seguro. |
| `stopAudioInputMeter` | `(meterId: string) => void` | Encerra e libera o medidor de microfone ativo com esse identificador; é seguro chamar quando não há medidor correspondente ativo. |
| `isFoldableDevice` | `() => boolean` | Detecta dispositivos de tela dupla e dobraveis usando media queries CSS screen-spanning. |
| `isHdrSupported` | `() => boolean` | Verifica se o display atual suporta conteudo de alta faixa dinamica (HDR). |
| `getDisplayRefreshRate` | `() => Promise<i32>` | Mede a taxa de atualização do monitor em Hertz por amostragem de quadros e retorna `60` quando o navegador não fornece `requestAnimationFrame`. |
| `resizeImage` | `(dataUrl: string, maxW: i32, maxH: i32, quality?: f64) => Promise<Result<string, WebError>>` | Redimensiona a imagem no cliente via canvas HTML5 preservando a proporção ou retorna erro estruturado de decodificação, dimensões, canvas ou transformação. |
| `cropImage` | `(dataUrl: string, x: i32, y: i32, w: i32, h: i32) => Promise<Result<string, WebError>>` | Recorta uma região retangular da imagem no cliente e gera uma PNG data URL ou retorna erro estruturado de decodificação, limites, canvas ou transformação. |
| `getVisualViewportHeight` | `() => f64` | Retorna altura exata do visual viewport compensando teclado virtual em dispositivos moveis. |
| `isVirtualKeyboardOpen` | `() => boolean` | Detecta se o teclado virtual movel na tela esta visivel no momento. |
| `observeElementSize` | `(selector: string, onResize: (w: f64, h: f64) => void) => () => void` | Observa alteracoes de dimensoes de elemento via ResizeObserver com limpeza automatica. |
| `observeElementVisibility` | `(selector: string, onVisibility: (visible: boolean) => void) => () => void` | Observa interseccao do elemento com o viewport via IntersectionObserver com descarte. |
| `getMemoryUsageInfo` | `() => string` | Retorna metricas de heap JS (usado, total e limite de heap) em string JSON. |
| `showModalDialog` | `(selector: string) => void` | Abre elemento nativo HTML5 dialog como dialogo modal com backdrop. |
| `closeModalDialog` | `(selector: string) => void` | Fecha elemento nativo HTML5 dialog. |
| `isModalDialogOpen` | `(selector: string) => boolean` | Verifica se elemento nativo HTML5 dialog esta aberto no momento. |
| `createVirtualList` | `(containerSelector: string, totalCount: i32, itemHeight: i32, onRangeChange: (start: i32, end: i32) => void) => () => void` | Virtualiza listas grandes renderizando apenas elementos da janela visivel por rolagem. |
| `createLazyImage` | `(selector: string, placeholderUrl?: string) => () => void` | Carrega imagens sob demanda quando visiveis no viewport com placeholder desfocado opcional. |
| `createSkeleton` | `(selector: string, animationType?: string) => () => void` | Injeta animacao de carregamento de esqueleto (shimmer ou pulse) no elemento alvo. |
| `runWorkerTask` | `(workerScriptUrl: string, payloadJson: string) => Promise<Result<string, WebError>>` | Despacha uma computação para um Web Worker dedicado e retorna o resultado JSON ou um erro estruturado do worker. |
| `createWorkerPool` | `(workerScriptUrl: string, poolSize?: i32) => (taskPayload: string) => Promise<Result<string, WebError>>` | Gerencia um pool round-robin de Web Workers reutilizáveis; falhas das tarefas são resolvidas como `Err(WebError)`. |
| `createSpeechRecognizer` | `(lang: string, onResult: (text: string, isFinal: boolean) => void) => (cmd: string) => void` | Controla reconhecimento de voz Web Speech API com comandos start, stop e abort; remove o handler de resultado e ignora resultados após o descarte do owner. |
| `speakText` | `(text: string, lang?: string, pitch?: f64, rate?: f64) => void` | Sintetiza voz falada a partir de texto usando a API Web Speech SpeechSynthesis. |
| `createSpatialAudio` | `(audioSelector: string, x: f64, y: f64, z: f64) => (newX: f64, newY: f64, newZ: f64) => void` | Configura panner de audio 3D espacializado posicionando fontes sonoras no espaco virtual. |
| `createBarcodeScanner` | `(videoSelector: string, onDetected: (code: string) => void) => () => void` | Escaneia continuamente códigos QR e de barras do stream de vídeo via BarcodeDetector API; ignora resultados de detecção recebidos após o descarte. |
| `extractDominantColor` | `(dataUrl: string) => Promise<Result<string, WebError>>` | Amostra dados de pixels de data URL de imagem e extrai codigo hex da cor RGB dominante. |
| `createGamepad` | `(gamepadIndex?: i32) => () => string` | Consulta posicoes de eixos e botoes de gamepad conectado como string JSON. |
| `vibrateDevicePattern` | `(patternCsv: string) => boolean` | Dispara padrao complexo de pulsos de vibracao em dispositivos moveis compativeis. |
| `createWheelZoom` | `(selector: string, onZoom: (factor: f64) => void) => () => void` | Captura eventos de rolagem da roda do mouse calculando fator de zoom suavizado. |
| `createBroadcastChannel` | `(channelName: string, onMessage: (msg: string) => void) => (msg: string) => void` | Estabelece canal de comunicacao entre abas transmitindo mensagens na mesma origem. |
| `createSharedWorker` | `(scriptUrl: string, onMessage: (msg: string) => void) => (msg: string) => void` | Conecta a thread de worker compartilhado acessivel entre multiplas abas ou janelas. |
| `getBatteryStatus` | `() => Promise<Result<string, WebError>>` | Retorna o status da bateria em JSON ou um erro estruturado de suporte ou leitura. |
| `getEffectiveBandwidth` | `() => f64` | Retorna estimativa de velocidade de downlink da rede em megabits por segundo (Mbps). |
| `getRoundTripTime` | `() => i32` | Retorna tempo estimado de ida e volta (RTT) de latencia de rede em milissegundos. |
| `createA11yAnnouncer` | `() => (message: string, politeness?: string) => void` | Cria regiao live de acessibilidade para leitores de tela com atualizacoes dinamicas de texto. |
| `trapFocusWithin` | `(selector: string) => () => void` | Aprisiona navegacao por foco do teclado estritamente dentro de container modal. |
| `createClickRipple` | `(selector: string) => () => void` | Anexa animacao de ondulacao ripple ao elemento interativo em resposta ao clique. |
| `supportsCssSelector` | `(selector: string) => boolean` | Valida se o motor CSS do navegador suporta nativamente o seletor informado. |
| `getScrollbarWidth` | `() => f64` | Mede largura da barra de rolagem do sistema em pixels via elemento invisivel. |
| `scrollIntoViewSmooth` | `(selector: string, block?: string) => void` | Rola viewport suavemente para alinhar elemento alvo no topo, centro ou base. |
| `createScrollSpy` | `(headingsSelector: string, onActive: (activeId: string) => void) => () => void` | Rastreia rolagem da pagina destacando o identificador da secao de navegacao ativa. |
| `createVirtualScrollWindow` | `(totalCount: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32) => string` | Calcula offsets e indices de corte para rolagem virtual retornando inicio, fim e alturas em JSON. |
| `createMediaQueryList` | `(query: string, onChange: (matches: boolean) => void) => () => void` | Escuta estado de correspondencia de media query CSS com disparo inicial e descarte de eventos. |
| `createEyeDropperPicker` | `() => Promise<Result<string, WebError>>` | Abre a ferramenta EyeDropper do navegador e retorna uma cor ou um erro estruturado de suporte, contexto, cancelamento ou operação. |
| `isEyeDropperAvailable` | `() => boolean` | Verifica se a API EyeDropper de captura de cor na tela e suportada nativamente. |
| `createAudioVisualizer` | `(audioSelector: string, canvasSelector: string, mode?: string) => () => void` | Conecta analisador Web Audio a canvas HTML renderizando barras de frequencia em tempo real. |
| `captureElementScreenshot` | `(selector: string) => Promise<Result<string, WebError>>` | Renderiza uma subárvore do DOM em data URL PNG ou retorna um erro estruturado de seletor, DOM, canvas, limite de dimensões ou renderização; as capturas são limitadas a 16.384 pixels por lado e 64 megapixels. |
| `keepScreenAwake` | `(enable: boolean) => Promise<Result<boolean, WebError>>` | Solicita ou libera o Screen Wake Lock; API indisponível, contexto inseguro e falhas de solicitação ou liberação retornam erros estruturados. |
| `isScreenWakeLockSupported` | `() => boolean` | Verifica se a API Screen Wake Lock e suportada pelo sistema operacional e navegador. |
| `sendBeaconData` | `(url: string, payload: string) => boolean` | Transmite telemetria e analiticos de forma assincrona e confiavel via navigator.sendBeacon. |
| `createSystemNotification` | `(title: string, body?: string, iconUrl?: string) => Promise<Result<boolean, WebError>>` | Exibe uma notificação; permissão negada, API indisponível, título inválido e falhas do navegador retornam erros estruturados. |
| `createWebShareTarget` | `(title: string, text?: string, url?: string) => Promise<Result<boolean, WebError>>` | Abre o compartilhamento nativo; API indisponível, cancelamento do usuário e falhas do navegador retornam erros estruturados. |
| `isWebShareSupported` | `() => boolean` | Verifica se a Web Share API nativa esta disponivel no ambiente de execucao. |
| `setDocumentCssVariable` | `(name: string, value: string, selector?: string) => void` | Define valor de variavel CSS customizada dinamicamente no elemento raiz ou seletor indicado. |
| `createDebounceDispatcher` | `(delayMs: i32, onTrigger: (arg: string) => void) => (arg: string) => void` | Adia execucao de eventos de string ate transcorrer periodo de inatividade em milissegundos. |
| `createThrottleDispatcher` | `(intervalMs: i32, onTrigger: (arg: string) => void) => (arg: string) => void` | Limita taxa de disparo de eventos de string para no maximo uma vez a cada intervalo de milissegundos. |
| `createWebSocketClient` | `(url: string, onOpen: () => void, onMessage: (msg: string) => void, onClose: () => void) => (msg: string) => void` | Gerencia conexao bidirecional WebSocket persistente com eventos de ciclo de vida e envio. |
| `isTouchScreenDevice` | `() => boolean` | Detecta se o dispositivo possui hardware de entrada por toque via navigator.maxTouchPoints. |
| `createIndexedDbClient` | `(dbName: string, storeName: string) => (action: string, key?: string, value?: string) => Promise<Result<string, WebError>>` | Cliente chave-valor assíncrono do IndexedDB; leituras e mutações bem-sucedidas retornam `Ok`, inclusive `Ok("")` quando não há valor, enquanto configuração ou ação inválida e falhas do navegador retornam `Err` estruturado; ele cria uma store ausente atualizando a versão do banco, fecha cada conexão de transação e tenta novamente conflitos de versão causados por atualizações concorrentes. |
| `createPointerLock` | `(selector: string, onMove: (dx: f64, dy: f64) => void) => () => void` | Aprisiona cursor do mouse dentro de elemento para movimentacao 3D e manipulacao de canvas. |
| `isPointerLockActive` | `() => boolean` | Verifica se o travamento de ponteiro do mouse esta atualmente ativo em algum elemento. |
| `createIdleCallback` | `(onIdle: (timeRemaining: f64) => void, timeoutMs?: i32) => () => void` | Posterga tarefas de baixa prioridade para periodos ociosos do navegador via requestIdleCallback. |
| `createNetworkBandwidthSampler` | `(onSample: (mbps: f64) => void) => () => void` | Monitora mudancas na velocidade de downlink da rede emitindo estimativas em megabits por segundo. |
| `createUrlSearchParams` | `(queryString: string) => (action: string, key?: string, value?: string) => string` | Manipula parametros de consulta URL com suporte a get, set, has, delete e serializacao. |
| `createScrollToOffset` | `(selector: string, top: i32, left?: i32, smooth?: boolean) => void` | Rola container ou documento para coordenadas de pixel exatas com animacao suave opcional. |
| `createHighlightSearch` | `(selector: string, term: string, highlightClass?: string) => () => void` | Destaca ocorrencias de texto pesquisado dentro de elemento do DOM com limpeza automatica. |
| `createIntersectionObserverRatio` | `(selector: string, onRatio: (ratio: f64) => void) => () => void` | Observa mudancas na taxa de intersecao do elemento chamando callback com visibilidade normalizada. |
| `createClipboardListener` | `(onPaste: (text: string) => void) => () => void` | Escuta eventos globais de colar e extrai o texto da area de transferencia com limpeza. |
| `createFileDropReader` | `(selector: string, onRead: (fileName: string, content: string) => void) => () => void` | Gerencia arrastar e soltar de arquivos lendo arquivos de texto soltos assincronamente. |
| `createBeforeUnloadPrompt` | `(message: string, isDirty: () => boolean) => () => void` | Intercepta beforeunload da janela solicitando confirmacao se houver alteracoes nao salvas. |
| `isOnlineConnection` | `() => boolean` | Retorna booleano indicando se o navegador possui conectividade ativa com a internet. |
| `createFontLoader` | `(fontFamily: string, fontUrl: string) => Promise<Result<boolean, WebError>>` | Carrega e registra uma fonte web; suporte ausente, entrada inválida e falha de carregamento retornam `WebError`. |
| `isFontAvailable` | `(fontFamily: string) => boolean` | Verifica se a familia de fontes especificada esta disponivel e carregada no documento. |
| `createCookieStore` | `(cookieName: string) => (action: string, value?: string, maxAgeSecs?: i32) => string` | Fornece um acessor de cookie com nomes e valores codificados em percentuais; `has` retorna a string `true` ou `false`, e valores armazenados malformados retornam uma string vazia. |
| `createDomMutationWatcher` | `(selector: string, onMutation: (mutatedCount: i32) => void) => () => void` | Observa mutacoes de filhos e atributos no DOM do elemento notificando contagem de mutacoes. |
| `getDeviceCpuCores` | `() => i32` | Retorna a contagem de processadores lógicos de `navigator.hardwareConcurrency` ou `0` quando o valor não está disponível. |
| `createWorkerTaskQueue` | `(workerUrl: string, concurrency?: i32) => (taskPayload: string) => Promise<Result<string, WebError>>` | Despacha tarefas paralelas por Web Workers e comunica falhas com `Result`. |
| `createPageVisibilityTracker` | `(onVisible: () => void, onHidden: () => void) => () => void` | Rastreia visibilidade da pagina acionando callbacks quando a aba fica visivel ou oculta. |
| `createScreenOrientationLock` | `(orientation: string) => Promise<Result<boolean, WebError>>` | Bloqueia a orientação da tela para retrato ou paisagem ou retorna um erro estruturado do navegador. |
| `unlockScreenOrientationLock` | `() => void` | Desbloqueia orientacao da tela retornando o controle para a rotacao automatica do sistema. |
| `createCssClassToggle` | `(selector: string, className: string, when: boolean) => void` | Alterna condicionalmente classe CSS no elemento DOM correspondente baseado em booleano. |
| `createHoverCard` | `(targetSelector: string, cardSelector: string, delayMs?: i32) => () => void` | Controla visibilidade de card popover ao passar o mouse com atraso configuravel. |
| `createLongPressListener` | `(selector: string, delayMs: i32, onLongPress: () => void) => () => void` | Detecta um pressionamento sustentado de mouse ou toque; movimento, soltura, cancelamento do toque, cancelamento do ponteiro, descarte do owner ou a função retornada cancelam o trabalho pendente. O atraso `0` é aceito. |
| `createClickAwayListener` | `(targetSelector: string, onClickAway: () => void) => () => void` | Dispara o callback em cliques fora do alvo e respeita os caminhos compostos de eventos em Shadow DOM aberto. |
| `createSessionStorageStore` | `(key: string, initialValue: string) => (action: string, val?: string) => string` | Cria acessor reativo de session storage com acoes get, set, delete e clear. |
| `createLocalStorageStore` | `(key: string, initialValue: string) => (action: string, val?: string) => string` | Cria acessor reativo de local storage com acoes get, set, delete e clear. |
| `createFpsMeter` | `(onFpsUpdate: (fps: i32) => void) => () => void` | Mede taxa de quadros de renderizacao via requestAnimationFrame emitindo quadros por segundo. |
| `createFocusTrapContainer` | `(containerSelector: string) => () => void` | Move o foco para dentro do contêiner, percorre os elementos focáveis atuais com Tab e Shift+Tab, torna temporariamente focável um contêiner vazio, restaura o foco anterior no descarte e remove seu listener com o owner. |
| `createSmoothScrollTop` | `(smooth?: boolean) => void` | Rola janela ou documento principal de forma suave ou instantanea para o topo. |
| `createSmoothScrollBottom` | `(smooth?: boolean) => void` | Rola janela ou documento principal de forma suave ou instantanea para o final. |
| `createDynamicFavicon` | `(emojiOrUrl: string) => void` | Atualiza dinamicamente o favicon do documento com URL de imagem ou emoji renderizado em canvas. |

## Contexto Reativo e Stores

`createContext` retorna um getter e setter reativos para um único valor. Ele funciona como um par de signal e não cria uma árvore de provedores e consumidores. `createStore` aceita um objeto simples ou array e retorna um proxy profundamente encapsulado junto de um atualizador superficial por valor; valores aninhados que não sejam objetos simples ou arrays permanecem sem proxy. Leituras dentro de uma computação ativa assinam a store, então atribuições e exclusões em qualquer nível de aninhamento notificam essa computação. O rastreamento da store usa atualmente uma única versão compartilhada, portanto uma mutação pode executar novamente computações que leem propriedades não relacionadas da mesma store.

```tyrus
import { createContext, createStore, effect } from "tyrus:web";

interface Settings {
    user: { name: string };
}

let [theme, setTheme] = createContext("light");
let [settings] = createStore<Settings>({ user: { name: "Ada" } });

effect((): void => {
    print(theme() + ": " + settings.user.name);
});

setTheme("dark");
settings.user.name = "Grace";
```

## Ciclo de vida dos owners de componentes

Cada componente funcional renderizado pertence ao owner do ramo de DOM que o criou. Substituir ou remover um ramo de `<Show>`, `<Switch>` ou `<Dynamic>` descarta seus effects e callbacks de cleanup; selecioná-lo novamente cria um owner novo e um estado local novo para seus signals. Um `<For>` com chave mantém o owner e o estado local do componente de um item com a mesma chave enquanto atualiza suas props e seu índice; remover a chave descarta o owner. Listas sem chave tratam as posições como identidade dos itens e podem reutilizar o estado pela posição.

## Resultados estruturados de operações do navegador

`getCurrentPosition`, `getBattery`, `requestWakeLock`, `releaseWakeLock`, `registerServiceWorker` e `unregisterServiceWorker` são resolvidas com `Ok(value)` em caso de sucesso e `Err(WebError)` em caso de falha; falhas recuperáveis não rejeitam essas Promises. `WebError.code` é estável para a lógica do programa: geolocalização usa `ERR_WEB_GEOLOCATION_UNSUPPORTED`, `ERR_WEB_GEOLOCATION_SECURE_CONTEXT`, `ERR_WEB_GEOLOCATION_PERMISSION_DENIED`, `ERR_WEB_GEOLOCATION_TIMEOUT` e `ERR_WEB_GEOLOCATION_FAILED`; bateria usa `ERR_WEB_BATTERY_UNSUPPORTED` e `ERR_WEB_BATTERY_READ_FAILED`; Wake Lock usa `ERR_WEB_WAKE_LOCK_UNSUPPORTED`, `ERR_WEB_WAKE_LOCK_SECURE_CONTEXT`, `ERR_WEB_WAKE_LOCK_REQUEST_FAILED`, `ERR_WEB_WAKE_LOCK_ABORTED` e `ERR_WEB_WAKE_LOCK_RELEASE_FAILED`; Service Worker usa `ERR_WEB_SERVICE_WORKER_UNSUPPORTED`, `ERR_WEB_SERVICE_WORKER_SECURE_CONTEXT`, `ERR_WEB_SERVICE_WORKER_REGISTER_FAILED` e `ERR_WEB_SERVICE_WORKER_UNREGISTER_FAILED`. O helper JSON legado `getBatteryStatus` também retorna `Result<string, WebError>`; sua string JSON de sucesso usa os mesmos códigos de erro da bateria. Tela cheia usa `ERR_WEB_FULLSCREEN_UNSUPPORTED`, `ERR_WEB_FULLSCREEN_SECURE_CONTEXT`, `ERR_WEB_FULLSCREEN_ABORTED`, `ERR_WEB_FULLSCREEN_REQUEST_FAILED` e `ERR_WEB_FULLSCREEN_EXIT_FAILED`. Compartilhamento usa `ERR_WEB_SHARE_UNSUPPORTED`, `ERR_WEB_SHARE_SECURE_CONTEXT`, `ERR_WEB_SHARE_ABORTED`, `ERR_WEB_SHARE_PERMISSION_DENIED` e `ERR_WEB_SHARE_FAILED`; indicadores de aplicativo usam `ERR_WEB_BADGE_UNSUPPORTED`, `ERR_WEB_BADGE_SECURE_CONTEXT`, `ERR_WEB_BADGE_SET_FAILED` e `ERR_WEB_BADGE_CLEAR_FAILED`. Cache Storage usa `ERR_WEB_CACHE_UNSUPPORTED`, `ERR_WEB_CACHE_SECURE_CONTEXT`, `ERR_WEB_CACHE_PUT_FAILED`, `ERR_WEB_CACHE_MATCH_FAILED` e `ERR_WEB_CACHE_DELETE_FAILED`. EyeDropper usa `ERR_WEB_EYEDROPPER_UNSUPPORTED`, `ERR_WEB_EYEDROPPER_SECURE_CONTEXT`, `ERR_WEB_EYEDROPPER_ABORTED` e `ERR_WEB_EYEDROPPER_FAILED`; a captura de tela usa `ERR_WEB_SCREENSHOT_UNSUPPORTED`, `ERR_WEB_SCREENSHOT_INVALID_SELECTOR`, `ERR_WEB_SCREENSHOT_TARGET_NOT_FOUND`, `ERR_WEB_SCREENSHOT_CANVAS_UNAVAILABLE`, `ERR_WEB_SCREENSHOT_DIMENSIONS_INVALID` e `ERR_WEB_SCREENSHOT_RENDER_FAILED`.

Os helpers IndexedDB usam `ERR_WEB_INDEXEDDB_UNSUPPORTED`, `ERR_WEB_INDEXEDDB_OPEN_FAILED` e `ERR_WEB_INDEXEDDB_TRANSACTION_FAILED`; cache miss ainda resulta com sucesso em uma string vazia, e falhas de abertura/transação não se passam por dado vazio ou gravação bem-sucedida. A captura de câmera e microfone usa `ERR_WEB_MEDIA_UNSUPPORTED`, `ERR_WEB_MEDIA_SECURE_CONTEXT`, `ERR_WEB_MEDIA_PERMISSION_DENIED`, `ERR_WEB_MEDIA_ABORTED` e `ERR_WEB_MEDIA_REQUEST_FAILED`; a captura de tela usa os códigos correspondentes com prefixo `ERR_WEB_DISPLAY_CAPTURE_`. Ambas exigem contexto seguro e ativação do usuário; a captura de tela também exige uma nova escolha do usuário em cada solicitação.

`resizeImage`, `cropImage` e `extractDominantColor` retornam `Promise<Result<string, WebError>>`; falhas ao decodificar a imagem ou usar o canvas não retornam mais a origem como se a transformação tivesse sido bem-sucedida. Elas usam `ERR_WEB_IMAGE_CANVAS_UNSUPPORTED`, `ERR_WEB_IMAGE_DECODE_FAILED`, `ERR_WEB_IMAGE_DIMENSIONS_INVALID`, `ERR_WEB_IMAGE_CROP_OUT_OF_BOUNDS`, `ERR_WEB_IMAGE_CANVAS_CONTEXT_UNAVAILABLE`, `ERR_WEB_IMAGE_CANVAS_FAILED`, `ERR_WEB_IMAGE_TRANSFORM_FAILED`, `ERR_WEB_IMAGE_ENCODE_FAILED`, `ERR_WEB_IMAGE_INVALID_SOURCE` e `ERR_WEB_IMAGE_READ_FAILED`. As dimensões da transformação são limitadas a 16.384 pixels por lado e 64 megapixels para limitar o uso de memória do navegador. As coordenadas do recorte devem permanecer dentro da imagem decodificada.

```tyrus
import { cropImage, WebError } from "tyrus:web";

const cropAvatar = async (): Promise<void> => {
    const result = await cropImage("data:image/png;base64,...", 0, 0, 64, 64);
    match (result) {
        Ok(imageDataUrl) => { print(imageDataUrl); }
        Err(error) => { printError(error.code); }
    }
};
```

`createCanvasRecorder` retorna `Ok("recording")` ao iniciar, `Ok(blobUrl)` ao parar e `Ok("")` quando `stop` é chamado sem gravação ativa. Chamadas concorrentes a `stop` durante a finalização compartilham o mesmo resultado e a mesma URL blob; um novo início é rejeitado até a finalização terminar. Falhas de configuração, início duplicado, ação inválida, gravação, codificação, MIME não suportado e descarte do owner retornam `Err(WebError)` com códigos estáveis: `ERR_WEB_CANVAS_RECORDER_UNSUPPORTED`, `ERR_WEB_CANVAS_RECORDER_INVALID_SELECTOR`, `ERR_WEB_CANVAS_RECORDER_ELEMENT_NOT_FOUND`, `ERR_WEB_CANVAS_RECORDER_MIME_UNSUPPORTED`, `ERR_WEB_CANVAS_RECORDER_ALREADY_ACTIVE`, `ERR_WEB_CANVAS_RECORDER_INVALID_ACTION`, `ERR_WEB_CANVAS_RECORDER_START_FAILED`, `ERR_WEB_CANVAS_RECORDER_STOP_FAILED`, `ERR_WEB_CANVAS_RECORDER_ENCODE_FAILED` e `ERR_WEB_CANVAS_RECORDER_DISPOSED`. O descarte do owner que criou o recorder interrompe a gravação e suas tracks; revogue uma URL blob retornada com `revokeBlobUrl` quando ela deixar de ser necessária.

```tyrus
import { createCanvasRecorder, revokeBlobUrl, WebError } from "tyrus:web";

const recordCanvas = createCanvasRecorder("#preview", "video/webm");
const finishRecording = async (): Promise<void> => {
    const result = await recordCanvas("stop");
    match (result) {
        Ok(blobUrl) => { print(blobUrl); revokeBlobUrl(blobUrl); }
        Err(error) => { printError(error.code); }
    }
};
```

## Requisitos das APIs do Navegador

Os recursos do navegador têm diferentes requisitos de segurança e permissão. Acione APIs que exigem ativação transitória diretamente em um evento do usuário e trate a negação ou a falta de suporte na aplicação.

| Recurso do navegador | Requisitos |
|----------------------|------------|
| [Geolocalização](https://developer.mozilla.org/en-US/docs/Web/API/Geolocation_API) | Contexto seguro e permissão do usuário; a API não exige ativação transitória do usuário. |
| [Câmera e microfone](https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getUserMedia) | Contexto seguro e permissão explícita do usuário; o navegador e a Permissions Policy podem negar o acesso. |
| [Captura de tela](https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getDisplayMedia) | Contexto seguro, ativação transitória do usuário e uma nova escolha do usuário em cada solicitação de captura. |
| [Escrita na área de transferência](https://developer.mozilla.org/en-US/docs/Web/API/Clipboard/writeText) | Contexto seguro; navegadores podem exigir ativação transitória ou permissão para a área de transferência. |
| [Notificações](https://developer.mozilla.org/en-US/docs/Web/API/Notifications_API) | Contexto seguro e permissão do usuário; solicite a permissão em resposta a um gesto do usuário. |
| [Web Share](https://developer.mozilla.org/en-US/docs/Web/API/Web_Share_API) | Contexto seguro, ativação transitória do usuário e permissão na Permissions Policy `web-share`; o suporte varia conforme o navegador e o dispositivo. |
| [Tela cheia](https://developer.mozilla.org/en-US/docs/Web/API/Element/requestFullscreen) | Contexto seguro, ativação transitória do usuário e permissão na Permissions Policy `fullscreen`. |

`clipboardWriteText`, `clipboardReadText`, `copyToClipboard`, `readFromClipboard`, `copyElementText` e `clipboardWriteBlob` retornam `Ok(value)` em caso de sucesso e `Err(WebError)` em caso de falha. Os códigos distinguem contexto inseguro (`ERR_WEB_CLIPBOARD_SECURE_CONTEXT`), leitura ou escrita não suportada (`ERR_WEB_CLIPBOARD_READ_UNSUPPORTED`, `ERR_WEB_CLIPBOARD_WRITE_UNSUPPORTED`, `ERR_WEB_CLIPBOARD_RICH_WRITE_UNSUPPORTED`), seletor inválido ou sem elemento correspondente (`ERR_WEB_CLIPBOARD_INVALID_SELECTOR`, `ERR_WEB_CLIPBOARD_ELEMENT_NOT_FOUND`), permissão negada (`ERR_WEB_CLIPBOARD_PERMISSION_DENIED`), cancelamento (`ERR_WEB_CLIPBOARD_ABORTED`) e outras falhas de leitura ou escrita. Chame as operações diretamente a partir de um gesto do usuário, como um clique, pois os navegadores podem exigir ativação transitória. As APIs exigem um contexto seguro, normalmente HTTPS ou localhost.

`requestNotificationPermission` e `queryPermission` usam o mesmo contrato `Promise<Result<string, WebError>>`. Um estado de permissão resolvido, como `"denied"`, é um valor `Ok`; `Err` representa API indisponível, contexto inseguro, nome de permissão inválido, solicitação rejeitada ou consulta com falha. Solicite a permissão de notificação em resposta a um gesto do usuário. Os códigos são `ERR_WEB_NOTIFICATION_UNSUPPORTED`, `ERR_WEB_NOTIFICATION_SECURE_CONTEXT`, `ERR_WEB_NOTIFICATION_PERMISSION_DENIED`, `ERR_WEB_NOTIFICATION_REQUEST_FAILED`, `ERR_WEB_PERMISSION_QUERY_UNSUPPORTED`, `ERR_WEB_PERMISSION_SECURE_CONTEXT`, `ERR_WEB_PERMISSION_INVALID_NAME`, `ERR_WEB_PERMISSION_NAME_UNSUPPORTED` e `ERR_WEB_PERMISSION_QUERY_FAILED`.

```tyrus
import { copyToClipboard, WebError } from "tyrus:web";

const copyText = async (): Promise<void> => {
    const result = await copyToClipboard("Copied from Tyrus");
    match (result) {
        Ok(_) => print("Clipboard updated");
        Err(error) => printError(error.code);
    }
};
```

O harness de integração no navegador foi executado no Google Chrome 157.0.8103.78 e valida atualizações do DOM por signals, chunks de rota, prefetch, retry e o inspetor de desenvolvimento. Ele não concede nem testa permissões de dispositivos, área de transferência, notificações, compartilhamento ou tela cheia; esses recursos e outras versões de navegador não estão cobertos por esse resultado. Consulte a documentação vinculada da plataforma e teste no navegador e dispositivo de destino antes de depender desses recursos.
