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

`createWebSocket` fecha a conexão e `createWorker` encerra o worker quando o escopo ativo é descartado; o sender do worker não faz nada após o descarte. `createWorkerPool` encerra todos os workers, inclusive os ocupados, e rejeita as tarefas pendentes e em execução quando seu escopo é descartado. Ele também rejeita tarefas se nenhum worker puder ser criado. Sem um escopo ativo, cabe ao chamador encerrar esses recursos.

Cada componente funcional renderizado por `tyrus:web` executa sob um escopo filho. Effects, recursos e callbacks de `onCleanup` criados durante a chamada do componente pertencem a esse escopo. Quando um ramo reativo como `Show` substitui o componente, seu escopo e seus effects internos são descartados antes da renderização da substituição.

`Show` e `Switch` descartam o ramo ativo sempre que sua condição muda e criam um escopo novo para o ramo selecionado. Selecionar depois um ramo que já foi exibido cria novas instâncias de componentes e executa novamente seus callbacks de montagem.

`requestAnimationFrame`, `requestIdleCallback`, `createEventSource`, `animateElement`, `createSpatialAudio` e `createA11yAnnouncer` também vinculam seus recursos do navegador ao escopo ativo. Callbacks de frame executados liberam seus registros de limpeza; o descarte cancela callbacks pendentes, fecha fluxos de eventos e contextos de áudio, cancela animações e desativa anúncios. A região compartilhada de acessibilidade só é removida quando foi criada pelo Tyrus e seu último announcer proprietário é descartado.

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
| `prefersColorScheme` | `() => string` | Retorna `"dark"` ou `"light"` conforme a preferência de tema do sistema operacional. |
| `prefersReducedMotion` | `() => boolean` | Retorna true se o usuário configurou redução de efeitos visuais de movimento. |
| `setCssVariable` | `(name: string, value: string) => void` | Define o valor de uma variável CSS customizada no elemento raiz do documento. |
| `getCssVariable` | `(name: string) => string` | Lê o valor computado de uma variável CSS customizada. |
| `requestFullscreen` | `() => Promise<void>` | Solicita a exibição do documento em tela cheia. |
| `exitFullscreen` | `() => Promise<void>` | Encerra a exibição em tela cheia se estiver ativa. |
| `isFullscreen` | `() => boolean` | Retorna true se o documento estiver atualmente em modo tela cheia. |
| `requestIdleCallback` | `(fn: () => void) => i32` | Agenda tarefa de baixa prioridade durante períodos ociosos da thread de UI. |
| `cancelIdleCallback` | `(id: i32) => void` | Cancela uma tarefa ociosa agendada previamente. |
| `speak` | `(text: string) => void` | Sintetiza voz a partir de texto via Web Speech Synthesis API. |
| `cancelSpeech` | `() => void` | Cancela qualquer reprodução de síntese de fala em andamento. |
| `share` | `(title: string, text: string, url: string) => Promise<void>` | Aciona o diálogo nativo de compartilhamento do dispositivo. |
| `canShare` | `() => boolean` | Retorna true se o dispositivo suportar compartilhamento nativo. |
| `requestNotificationPermission` | `() => Promise<string>` | Solicita autorização ao usuário para exibir notificações do sistema. |
| `showNotification` | `(title: string, body: string) => void` | Exibe uma notificação nativa do sistema operacional. |
| `setAppBadge` | `(count: i32) => Promise<void>` | Define um indicador numérico no ícone do aplicativo. |
| `clearAppBadge` | `() => Promise<void>` | Remove o indicador numérico do ícone do aplicativo. |
| `windowWidth` | `() => i32` | Retorna a largura interna da janela do navegador em pixels. |
| `windowHeight` | `() => i32` | Retorna a altura interna da janela do navegador em pixels. |
| `windowScrollX` | `() => i32` | Retorna a coordenada horizontal atual de rolagem da janela. |
| `windowScrollY` | `() => i32` | Retorna a coordenada vertical atual de rolagem da janela. |
| `getCurrentPosition` | `() => Promise<GeoPosition>` | Obtém as coordenadas geográficas atuais do dispositivo via geolocalização. |
| `getBattery` | `() => Promise<BatteryInfo>` | Retorna informações de status e nível de bateria do dispositivo. |
| `requestWakeLock` | `() => Promise<boolean>` | Impede que a tela do dispositivo apague ou entre em repouso. |
| `releaseWakeLock` | `() => Promise<void>` | Libera a trava de tela ativa permitindo repouso normal. |
| `broadcastPost` | `(channel: string, message: string) => void` | Transmite uma mensagem para todas as abas no canal especificado. |
| `broadcastSubscribe` | `(channel: string, handler: (message: string) => void) => () => void` | Inscreve-se para mensagens em um canal de broadcast com descarte automático. |
| `registerServiceWorker` | `(scriptUrl: string) => Promise<boolean>` | Registra um Service Worker para cache e execução offline. |
| `unregisterServiceWorker` | `() => Promise<boolean>` | Remove o registro ativo do Service Worker. |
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
| `idbSet` | `(key: string, value: string) => Promise<boolean>` | Armazena um par chave-valor no IndexedDB. |
| `idbGet` | `(key: string) => Promise<string>` | Recupera um registro por chave do IndexedDB. |
| `idbDelete` | `(key: string) => Promise<boolean>` | Remove uma entrada por chave do IndexedDB. |
| `idbClear` | `() => Promise<boolean>` | Remove todos os registros armazenados no IndexedDB. |
| `watchPosition` | `(callback: (pos: GeoPosition) => void) => i32` | Monitora continuamente a posicao geografica do dispositivo. |
| `clearWatch` | `(watchId: i32) => void` | Cancela o monitoramento de posicao geografica. |
| `createWebSocket` | `(url: string, onMessage: (msg: string) => void) => (data: string) => void` | Abre uma conexao WebSocket e retorna a funcao para envio de dados. |
| `createEventSource` | `(url: string, onMessage: (msg: string) => void) => () => void` | Estabelece conexao Server-Sent Events (SSE) e retorna rotina de fechamento. |
| `createWorker` | `(scriptUrl: string, onMessage: (msg: string) => void) => (data: string) => void` | Cria uma thread dedicada de Web Worker e retorna a funcao postMessage. |
| `createMutationObserver` | `(selector: string, callback: () => void) => () => void` | Observa mutacoes na arvore DOM no seletor e retorna funcao de limpeza. |
| `getUserMedia` | `() => Promise<boolean>` | Solicita acesso a dispositivos de midia do usuario (camera e microfone). |
| `getDisplayMedia` | `() => Promise<boolean>` | Solicita ao usuario a captura de tela ou janela do sistema. |
| `cachePut` | `(cacheName: string, url: string, content: string) => Promise<boolean>` | Armazena uma resposta na Cache Storage API do navegador. |
| `cacheMatch` | `(cacheName: string, url: string) => Promise<string>` | Recupera conteudo armazenado na Cache Storage API. |
| `cacheDelete` | `(cacheName: string, url: string) => Promise<boolean>` | Remove uma entrada da Cache Storage API. |
| `createContext` | `<T>(defaultValue: T) => [() => T, (value: T) => void]` | Cria par de provedor e consumidor de contexto para injecao na arvore. |
| `createStore` | `<T>(initialValue: T) => [T, (updater: (prev: T) => T) => void]` | Cria uma store reativa com proxy para estruturas complexas de estado. |
| `windowSize` | `() => [() => i32, () => i32]` | Retorna leitores reativos para innerWidth e innerHeight da janela. |
| `windowScroll` | `() => [() => i32, () => i32]` | Retorna leitores reativos para scrollX e scrollY da janela. |
| `inViewport` | `(selector: string) => () => boolean` | Retorna sinal reativo indicando se o elemento esta visivel no viewport. |
| `scrollIntoView` | `(selector: string, smooth?: boolean) => void` | Rola o elemento correspondente para dentro da area visivel. |
| `cryptoRandomUUID` | `() => string` | Gera um identificador UUID v4 criptograficamente seguro. |
| `queryPermission` | `(name: string) => Promise<string>` | Consulta o status de permissao do navegador (granted, denied, prompt). |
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
| `fetchText` | `(url: string) => Promise<string>` | Executa requisicao HTTP GET e retorna o texto da resposta. |
| `putJson` | `<T>(url: string, body: unknown) => Promise<T>` | Executa requisicao HTTP PUT com payload JSON. |
| `patchJson` | `<T>(url: string, body: unknown) => Promise<T>` | Executa requisicao HTTP PATCH com payload JSON. |
| `deleteJson` | `<T>(url: string) => Promise<T>` | Executa requisicao HTTP DELETE e analisa a resposta JSON. |
| `base64Encode` | `(raw: string) => string` | Codifica uma string UTF-8 em formato Base64. |
| `base64Decode` | `(encoded: string) => string` | Decodifica uma string Base64 para texto simples. |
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
| `getStorageEstimate` | `() => Promise<StorageEstimate>` | Consulta cota e uso de armazenamento via StorageManager API. |
| `isStoragePersisted` | `() => Promise<boolean>` | Verifica se o armazenamento persistente foi concedido ao site. |
| `requestStoragePersistence` | `() => Promise<boolean>` | Solicita persistencia permanente de dados contra descarte automatico. |
| `getElementRect` | `(selector: string) => DomRect` | Obtem coordenadas geometricas e dimensoes do elemento via getBoundingClientRect. |
| `animateElement` | `(selector: string, keyframesJson: string, optionsJson?: string) => () => void` | Executa animacoes aceleradas por hardware com rotina de cancelamento. |
| `getSpeechVoices` | `() => string[]` | Lista nomes de perfis de voz suportados pela sintese vocal do navegador. |
| `getScreenOrientation` | `() => string` | Retorna o tipo de orientacao da tela (por exemplo landscape-primary). |
| `lockScreenOrientation` | `(orientation: string) => Promise<boolean>` | Bloqueia a orientacao da tela no modo solicitado. |
| `unlockScreenOrientation` | `() => void` | Libera bloqueios de orientacao da tela. |
| `copyToClipboard` | `(text: string) => Promise<boolean>` | Grava texto na area de transferencia via Async Clipboard API. |
| `readFromClipboard` | `() => Promise<string>` | Le texto da area de transferencia via Async Clipboard API. |
| `watch` | `<T>(accessor: () => T, callback: (current: T, prev: T) => void) => () => void` | Observa uma computacao reativa e dispara um callback com valores anterior e atual. |
| `createPrevious` | `<T>(accessor: () => T) => () => T?` | Cria um acessor reativo que retorna o valor anterior de um sinal ou computacao. |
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
| `playTone` | `(freq: f64, durationMs: f64, typeName?: string) => void` | Sintetiza um tom oscilador de audio atraves da Web Audio API. |
| `performanceMark` | `(markName: string) => void` | Cria uma marca temporal na linha do tempo de desempenho do navegador. |
| `performanceMeasure` | `(measureName: string, startMark?: string, endMark?: string) => f64` | Mede a duracao decorrida entre marcas de desempenho em milissegundos. |
| `clearPerformanceMarks` | `(name?: string) => void` | Limpa marcas de desempenho armazenadas da memoria do navegador. |
| `clearPerformanceMeasures` | `(name?: string) => void` | Limpa medicoes de desempenho armazenadas da memoria do navegador. |
| `calculateVirtualWindow` | `(totalItems: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32, overscan?: i32) => VirtualWindow` | Limita as entradas a inteiros válidos, mantém o intervalo visível dentro da quantidade de itens mesmo quando scrollTop excede o conteúdo e limita as métricas em pixels a i32::MAX. |
| `buildUrl` | `(base: string, paramsJson: string) => string` | Formata uma string de URL com parametros de consulta de busca serializados. |
| `matchRoute` | `(pattern: string, path: string) => string?` | Compara um padrao de rota com um caminho e retorna parametros como string JSON. |
| `setElementStyle` | `(selector: string, property: string, value: string) => void` | Modifica diretamente propriedade de estilo CSS inline no elemento correspondente. |
| `getElementStyle` | `(selector: string, property: string) => string` | Obtem valor computado de propriedade de estilo CSS do elemento correspondente. |
| `insertHtml` | `(selector: string, position: string, html: string) => void` | Insere marcacao HTML adjacente ao elemento correspondente ao seletor. |
| `removeElement` | `(selector: string) => void` | Remove o elemento correspondente ao seletor da arvore DOM. |
| `cryptoDigest` | `(algorithm: string, data: string) => Promise<string>` | Calcula hash criptografico em hexadecimal via Web Crypto API. |
| `cryptoRandomBytes` | `(length: i32) => string` | Gera bytes aleatorios criptograficamente seguros em string hexadecimal. |
| `formatNumber` | `(value: f64, locale?: string, currency?: string) => string` | Formata valor numerico com regras de internacionalizacao via Intl.NumberFormat. |
| `formatDateTime` | `(epochMs: f64, locale?: string, dateStyle?: string) => string` | Formata timestamp em representacao localizada de data e hora. |
| `formatRelativeTime` | `(value: f64, unit: string, locale?: string) => string` | Formata diferenca de tempo relativo usando Intl.RelativeTimeFormat. |
| `getDevicePixelRatio` | `() => f64` | Retorna multiplicador de resolucao de proporcao de pixel do dispositivo. |
| `isTouchDevice` | `() => boolean` | Detecta se o dispositivo suporta interacoes de toque em tela. |
| `idbGetAllKeys` | `() => Promise<string[]>` | Recupera todas as chaves primarias da loja padrao do IndexedDB. |
| `idbCount` | `() => Promise<i32>` | Conta o total de registros armazenados na loja padrao do IndexedDB. |
| `compressString` | `(data: string, format?: string) => Promise<string>` | Comprime dados de texto usando CompressionStream e retorna em base64. |
| `decompressString` | `(base64Data: string, format?: string) => Promise<string>` | Descomprime payload em base64 usando DecompressionStream de volta para texto. |
| `requestPointerLock` | `(selector: string) => Promise<boolean>` | Solicita bloqueio de captura de ponteiro para interacoes de mouse. |
| `exitPointerLock` | `() => void` | Libera bloqueio de captura de ponteiro ativo. |
| `isPointerLocked` | `() => boolean` | Verifica se o bloqueio de ponteiro esta ativo em algum elemento. |
| `getGamepadCount` | `() => i32` | Retorna contagem de gamepads fisicos atualmente conectados. |
| `scrollToElement` | `(selector: string, behavior?: string) => void` | Rola a viewport para trazer o elemento correspondente a visao. |
| `encodeUriComponent` | `(val: string) => string` | Codifica um componente de URI escapando todos os delimitadores nao alfanumericos. |
| `decodeUriComponent` | `(val: string) => string` | Decodifica um componente de URI previamente codificado de volta aos caracteres originais. |
| `getReferrer` | `() => string` | Retorna a URL do documento de origem que direcionou a pagina atual. |
| `sleep` | `(ms: i32) => Promise<void>` | Pausa a execucao assincrona pela quantidade especificada de milissegundos. |
| `playAudio` | `(url: string) => Promise<void>` | Reproduz um recurso de audio diretamente de uma URL via API de Audio HTML. |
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
| `unescapeHtml` | `(escaped: string) => string` | Decodifica entidades HTML escapadas de volta para texto puro. |
| `stripHtml` | `(html: string) => string` | Remove todas as tags HTML retornando conteudo em texto simples limpo. |
| `truncate` | `(text: string, maxLength: i32, suffix?: string) => string` | Trunca texto que excede o comprimento maximo anexando sufixo configuravel. |
| `slugify` | `(text: string) => string` | Converte texto arbitrario em um slug alfanumerico amigavel para URLs. |
| `hexToRgb` | `(hex: string) => string` | Converte codigo de cor hexadecimal em formato CSS rgb. |
| `rgbToHex` | `(r: i32, g: i32, b: i32) => string` | Converte componentes inteiros vermelho, verde e azul em codigo hexadecimal. |
| `isDarkColor` | `(hex: string) => boolean` | Computa luminancia percebida para determinar se uma cor e visualmente escura. |
| `adjustBrightness` | `(hex: string, percent: i32) => string` | Ajusta o percentual de brilho de uma cor em codigo hexadecimal. |
| `downloadBlob` | `(content: string, filename: string, mimeType?: string) => void` | Dispara download de arquivo no navegador do cliente a partir de texto. |
| `setElementStyles` | `(selector: string, stylesJson: string) => void` | Aplica multiplos estilos CSS de uma vez no elemento via dicionario JSON. |
| `getElementScroll` | `(selector: string) => string` | Retorna posicoes de rolagem do conteiner como JSON com coordenadas x e y. |
| `setElementScroll` | `(selector: string, x: i32, y: i32, behavior?: string) => void` | Rola um elemento conteiner especifico ate as coordenadas informadas. |
| `isPictureInPictureSupported` | `() => boolean` | Verifica se o modo Picture-in-Picture de video e suportado pelo navegador. |
| `isPictureInPictureActive` | `() => boolean` | Verifica se algum elemento de video esta em modo Picture-in-Picture. |
| `copyElementText` | `(selector: string) => Promise<boolean>` | Le o conteudo textual do elemento e copia direto para a area de transferencia. |
| `stopAllAudio` | `() => void` | Pausa e reinicia a reproducao em todos os elementos de audio ativos na pagina. |
| `createSpring` | `(initial: f64, stiffness?: f64, damping?: f64) => [f64, (target: f64) => void]` | Cria uma mola fisica reativa que rastreia um valor numerico alvo. |
| `createTween` | `(initial: f64, durationMs?: f64, easing?: string) => [f64, (target: f64) => void]` | Cria um sinal de interpolacao numerica suave com transicao configuravel. |
| `createDraggable` | `(selector: string, onDrag: (x: f64, y: f64) => void) => () => void` | Vincula listeners de arrasto com ponteiro e emite deltas relativos. |
| `createSwipe` | `(selector: string, threshold: f64, onSwipe: (direction: string) => void) => () => void` | Detecta gestos de deslize por toque emitindo direcao esquerda, direita, cima ou baixo. |
| `createFocusTrap` | `(selector: string) => () => void` | Restringe navegacao por Tab dentro de conteiner modal com restauracao automatica. |
| `createFloating` | `(refSelector: string, floatSelector: string, placement?: string) => void` | Posiciona menu suspenso ou tooltip flutuante com deteccao de colisao. |
| `lockScroll` | `() => void` | Bloqueia rolagem do corpo do documento compensando a largura da barra de rolagem. |
| `unlockScroll` | `() => void` | Restaura a rolagem do corpo do documento e o espacamento original. |
| `measureElement` | `(selector: string) => string` | Retorna dimensoes do retangulo delimitador do elemento como JSON. |
| `getAudioFrequencyData` | `(fftSize?: i32) => string` | Retorna faixas do espectro de frequencia de bytes do analisador de audio como JSON. |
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
| `createCanvasRecorder` | `(canvasSelector: string, mimeType?: string) => (action: string) => Promise<string>` | Grava animacao de canvas HTML5 em fluxo de video e retorna URL blob de download. |
| `createAdaptiveRate` | `(baseIntervalMs: i32, onTick: () => void) => () => void` | Agendador dinamico ciente de bateria que ajusta frequencia conforme carga do dispositivo. |
| `isLowPowerMode` | `() => boolean` | Verifica se o dispositivo ou sistema operacional esta em modo de economia de energia. |
| `cryptoHmacSha256` | `(key: string, message: string) => Promise<string>` | Gera resumo de autenticacao HMAC SHA-256 em hexadecimal via Web Crypto API. |
| `secureErase` | `(selector: string) => void` | Limpa e zera entradas sensiveis de formularios e senhas da memoria e arvore DOM. |
| `computeMetrics` | `(numbersJson: string) => string` | Calcula metricas estatisticas (media, desvio padrao, min, max, mediana, p95, p99) em JSON. |
| `createSyncedStore` | `(key: string, initialJson: string, onSync: (data: string) => void) => (data: string) => void` | Sincroniza estado entre todas as abas do navegador com persistencia e difusao. |
| `serializeSignalSnapshot` | `() => string` | Serializa o estado de todos os sinais reativos registrados em string JSON portatil. |
| `restoreSignalSnapshot` | `(snapshotJson: string) => void` | Restaura valores de sinais reativos a partir de snapshot JSON anterior de modo atomico. |
| `createScrollProgress` | `(onProgress: (percent: f64) => void, selector?: string) => () => void` | Calcula continuamente o percentual de rolagem para barras e indicadores de leitura. |
| `createMachine` | `(configJson: string) => (event: string) => string` | Cria maquina de estados finitos declarativa com sinais e transicoes. |
| `createForm` | `(initialValuesJson: string) => (action: string, payload?: string) => string` | Controlador de formulário reativo com valores seguros, erros, campos tocados, validade, reset e estado de envio. |
| `createFieldValidator` | `(ruleName: string, param?: string) => (val: string) => string` | Regra de validacao componivel que retorna mensagem de erro ou string vazia. |
| `createSortableList` | `(containerSelector: string, onReorder: (from: i32, to: i32) => void) => () => void` | Reordenacao de lista por arrastar e soltar com callback de novos indices e limpeza. |
| `createKeyframeAnimation` | `(selector: string, keyframesJson: string, optionsJson?: string) => (cmd: string) => void` | Controlador de reproducao Web Animations API (WAAPI) com play, pause, reverse e cancel. |
| `createPanZoom` | `(containerSelector: string, optionsJson?: string) => () => void` | Tela interativa de movimentacao e zoom com arrasto de ponteiro e roda do mouse. |
| `createPeerConnection` | `(configJson: string, onIceCandidate: (c: string) => void, onTrack: (t: string) => void) => (action: string, payload?: string) => Promise<string>` | Conexao P2P WebRTC em tempo real gerenciando troca de offer, answer e candidatos ICE. |
| `getDeviceHeading` | `() => f64` | Retorna o rumo magnético mais recente da bússola em graus de 0.0 a 360.0. Quando chamado sob um owner ativo, compartilha um listener de orientação e o remove quando o último owner é descartado; fora de um owner, retorna a leitura atual sem assinar o evento. |
| `calculateGeoDistance` | `(lat1: f64, lon1: f64, lat2: f64, lon2: f64) => f64` | Calcula distancia geodesica entre duas coordenadas em metros pela formula de Haversine. |
| `createFileDropZone` | `(selector: string, onFiles: (manifestJson: string) => void) => () => void` | Zona de soltar arquivos extraindo nomes, tamanhos e tipos MIME. |
| `clipboardWriteBlob` | `(blobData: string, mimeType: string) => Promise<boolean>` | Escreve midia rica ou imagens diretamente na area de transferencia via Async Clipboard API. |
| `takePhoto` | `(videoSelector: string) => string` | Captura instantanea de quadro de elemento de video de webcam para PNG data URL. |
| `getAudioInputVolume` | `(streamSelector?: string) => f64` | Retorna nivel de volume VU em tempo real de entrada de microfone de 0.0 a 1.0. |
| `isFoldableDevice` | `() => boolean` | Detecta dispositivos de tela dupla e dobraveis usando media queries CSS screen-spanning. |
| `isHdrSupported` | `() => boolean` | Verifica se o display atual suporta conteudo de alta faixa dinamica (HDR). |
| `getDisplayRefreshRate` | `() => Promise<i32>` | Mede taxa de atualizacao do monitor em Hertz (como 60, 120 ou 144 Hz) por amostragem. |
| `resizeImage` | `(dataUrl: string, maxW: i32, maxH: i32, quality?: f64) => Promise<string>` | Redimensiona imagem no lado do cliente via canvas HTML5 preservando proporcao. |
| `cropImage` | `(dataUrl: string, x: i32, y: i32, w: i32, h: i32) => Promise<string>` | Recorta regiao retangular de imagem no lado do cliente gerando PNG data URL. |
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
| `runWorkerTask` | `(workerScriptUrl: string, payloadJson: string) => Promise<string>` | Despacha computacao pontual para Web Worker dedicado e retorna resultado em JSON. |
| `createWorkerPool` | `(workerScriptUrl: string, poolSize?: i32) => (taskPayload: string) => Promise<string>` | Gerencia pool round-robin de Web Workers reutilizaveis para tarefas assincronas paralelas. |
| `createSpeechRecognizer` | `(lang: string, onResult: (text: string, isFinal: boolean) => void) => (cmd: string) => void` | Controla reconhecimento de voz Web Speech API com comandos start, stop e abort. |
| `speakText` | `(text: string, lang?: string, pitch?: f64, rate?: f64) => void` | Sintetiza voz falada a partir de texto usando a API Web Speech SpeechSynthesis. |
| `createSpatialAudio` | `(audioSelector: string, x: f64, y: f64, z: f64) => (newX: f64, newY: f64, newZ: f64) => void` | Configura panner de audio 3D espacializado posicionando fontes sonoras no espaco virtual. |
| `createBarcodeScanner` | `(videoSelector: string, onDetected: (code: string) => void) => () => void` | Escaneia continuamente codigos QR e de barras de stream de video via BarcodeDetector API. |
| `extractDominantColor` | `(dataUrl: string) => Promise<string>` | Amostra dados de pixels de data URL de imagem e extrai codigo hex da cor RGB dominante. |
| `createGamepad` | `(gamepadIndex?: i32) => () => string` | Consulta posicoes de eixos e botoes de gamepad conectado como string JSON. |
| `vibrateDevicePattern` | `(patternCsv: string) => boolean` | Dispara padrao complexo de pulsos de vibracao em dispositivos moveis compativeis. |
| `createWheelZoom` | `(selector: string, onZoom: (factor: f64) => void) => () => void` | Captura eventos de rolagem da roda do mouse calculando fator de zoom suavizado. |
| `createBroadcastChannel` | `(channelName: string, onMessage: (msg: string) => void) => (msg: string) => void` | Estabelece canal de comunicacao entre abas transmitindo mensagens na mesma origem. |
| `createSharedWorker` | `(scriptUrl: string, onMessage: (msg: string) => void) => (msg: string) => void` | Conecta a thread de worker compartilhado acessivel entre multiplas abas ou janelas. |
| `getBatteryStatus` | `() => Promise<string>` | Consulta status de carregamento, nivel de bateria e tempos de carga em JSON. |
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
| `createEyeDropperPicker` | `() => Promise<string>` | Abre seletor de cores EyeDropper do navegador para amostrar pixels da tela em formato RGB hex. |
| `isEyeDropperAvailable` | `() => boolean` | Verifica se a API EyeDropper de captura de cor na tela e suportada nativamente. |
| `createAudioVisualizer` | `(audioSelector: string, canvasSelector: string, mode?: string) => () => void` | Conecta analisador Web Audio a canvas HTML renderizando barras de frequencia em tempo real. |
| `captureElementScreenshot` | `(selector: string) => Promise<string>` | Renderiza a subarvore de elemento do DOM diretamente em PNG data URL no cliente. |
| `keepScreenAwake` | `(enable: boolean) => Promise<boolean>` | Solicita ou libera Screen Wake Lock impedindo que o display do dispositivo apague ou escureca. |
| `isScreenWakeLockSupported` | `() => boolean` | Verifica se a API Screen Wake Lock e suportada pelo sistema operacional e navegador. |
| `sendBeaconData` | `(url: string, payload: string) => boolean` | Transmite telemetria e analiticos de forma assincrona e confiavel via navigator.sendBeacon. |
| `createSystemNotification` | `(title: string, body?: string, iconUrl?: string) => Promise<boolean>` | Exibe banner de notificacao nativa no sistema operacional gerenciando solicitacao de permissao. |
| `createWebShareTarget` | `(title: string, text?: string, url?: string) => Promise<boolean>` | Aciona folha de compartilhamento nativa para transmitir texto, links e titulos a outros apps. |
| `isWebShareSupported` | `() => boolean` | Verifica se a Web Share API nativa esta disponivel no ambiente de execucao. |
| `setDocumentCssVariable` | `(name: string, value: string, selector?: string) => void` | Define valor de variavel CSS customizada dinamicamente no elemento raiz ou seletor indicado. |
| `createDebounceDispatcher` | `(delayMs: i32, onTrigger: (arg: string) => void) => (arg: string) => void` | Adia execucao de eventos de string ate transcorrer periodo de inatividade em milissegundos. |
| `createThrottleDispatcher` | `(intervalMs: i32, onTrigger: (arg: string) => void) => (arg: string) => void` | Limita taxa de disparo de eventos de string para no maximo uma vez a cada intervalo de milissegundos. |
| `createWebSocketClient` | `(url: string, onOpen: () => void, onMessage: (msg: string) => void, onClose: () => void) => (msg: string) => void` | Gerencia conexao bidirecional WebSocket persistente com eventos de ciclo de vida e envio. |
| `isTouchScreenDevice` | `() => boolean` | Detecta se o dispositivo possui hardware de entrada por toque via navigator.maxTouchPoints. |
| `createIndexedDbClient` | `(dbName: string, storeName: string) => (action: string, key?: string, value?: string) => Promise<string>` | Interface chave-valor assincrona sobre IndexedDB com operacoes de get, set, delete e clear. |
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
| `createFontLoader` | `(fontFamily: string, fontUrl: string) => Promise<boolean>` | Carrega e registra fonte web dinamicamente no gerenciador de fontes do documento. |
| `isFontAvailable` | `(fontFamily: string) => boolean` | Verifica se a familia de fontes especificada esta disponivel e carregada no documento. |
| `createCookieStore` | `(cookieName: string) => (action: string, value?: string, maxAgeSecs?: i32) => string` | Fornece acessor de cookie com escopo suportando acoes get, set, delete e has. |
| `createDomMutationWatcher` | `(selector: string, onMutation: (mutatedCount: i32) => void) => () => void` | Observa mutacoes de filhos e atributos no DOM do elemento notificando contagem de mutacoes. |
| `getDeviceCpuCores` | `() => i32` | Retorna contagem de nucleos logicos do processador via navigator.hardwareConcurrency. |
| `createWorkerTaskQueue` | `(workerUrl: string, concurrency?: i32) => (taskPayload: string) => Promise<string>` | Despacha tarefas paralelas para pool de Web Workers retornando resultado em promise. |
| `createPageVisibilityTracker` | `(onVisible: () => void, onHidden: () => void) => () => void` | Rastreia visibilidade da pagina acionando callbacks quando a aba fica visivel ou oculta. |
| `createScreenOrientationLock` | `(orientation: string) => Promise<boolean>` | Bloqueia orientacao da tela para retrato ou paisagem em dispositivos moveis compativeis. |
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
