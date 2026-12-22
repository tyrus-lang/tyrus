---
title: HTTP e Rede
description: Requisite JSON e texto, abra sockets e fluxos de eventos e leia o estado da conexão no tyrus:web.
---

# HTTP e Rede

Estas funções conversam com servidores e descrevem a conexão do visitante. Os auxiliares HTTP retornam um `Result` em vez de lançar, então uma requisição que falha é tratada onde é feita.

## Funções

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `fetchJson` | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Executa uma requisição HTTP GET no navegador e retorna o JSON interpretado ou um erro estruturado. |
| `postJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Executa uma requisição HTTP POST com corpo JSON e retorna o JSON interpretado ou um erro estruturado. |
| `fetchText` | `(url: string, signal?: unknown) => Promise<Result<string, WebError>>` | Executa requisicao HTTP GET e retorna o texto ou um erro estruturado. |
| `putJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Executa requisicao HTTP PUT com payload JSON. |
| `patchJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Executa requisicao HTTP PATCH com payload JSON. |
| `deleteJson` | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Executa requisicao HTTP DELETE e analisa a resposta JSON. |
| `createWebSocket` | `(url: string, onMessage: (msg: string) => void) => (data: string) => void` | Abre uma conexao WebSocket e retorna a funcao para envio de dados. |
| `createWebSocketClient` | `(url: string, onOpen: () => void, onMessage: (msg: string) => void, onClose: () => void) => (msg: string) => void` | Gerencia conexao bidirecional WebSocket persistente com eventos de ciclo de vida e envio. |
| `createEventSource` | `(url: string, onMessage: (msg: string) => void) => () => void` | Estabelece conexao Server-Sent Events (SSE) e retorna rotina de fechamento. |
| `sendBeaconData` | `(url: string, payload: string) => boolean` | Transmite telemetria e analiticos de forma assincrona e confiavel via navigator.sendBeacon. |
| `createPeerConnection` | `(configJson: string, onIceCandidate: (c: string) => void, onTrack: (t: string) => void) => (action: string, payload?: string) => Promise<Result<string, WebError>>` | Conexão WebRTC para ofertas, respostas, descrições remotas, candidatos ICE e fechamento; configuração inválida, API indisponível, ação inválida e falhas de negociação retornam erros estruturados. |
| `isOnline` | `() => boolean` | Retorna true se o navegador possuir conectividade com a rede. |
| `isOnlineConnection` | `() => boolean` | Retorna booleano indicando se o navegador possui conectividade ativa com a internet. |
| `onOnlineChange` | `(callback: (online: boolean) => void) => () => void` | Monitora mudancas de conectividade de rede com descarte automatico. |
| `getNetworkInfo` | `() => NetworkInfo` | Retorna velocidade da conexão, tipo efetivo e métricas de rede. |
| `getNetworkType` | `() => string` | Retorna o tipo de conexao de rede ativa (wifi, cellular, ethernet, unknown). |
| `getConnectionEffectiveType` | `() => string` | Retorna a velocidade efetiva da conexao de rede (como 4g, 3g, 2g). |
| `getConnectionSaveData` | `() => boolean` | Verifica se o usuario ativou o modo de economia de dados na conexao de rede. |
| `getEffectiveBandwidth` | `() => f64` | Retorna estimativa de velocidade de downlink da rede em megabits por segundo (Mbps). |
| `getRoundTripTime` | `() => i32` | Retorna tempo estimado de ida e volta (RTT) de latencia de rede em milissegundos. |
| `createNetworkBandwidthSampler` | `(onSample: (mbps: f64) => void) => () => void` | Monitora mudancas na velocidade de downlink da rede emitindo estimativas em megabits por segundo. |
| `buildUrl` | `(base: string, paramsJson: string) => string` | Formata uma string de URL com parametros de consulta de busca serializados. |
| `createUrlSearchParams` | `(queryString: string) => (action: string, key?: string, value?: string) => string` | Manipula parametros de consulta URL com suporte a get, set, has, delete e serializacao. |
| `prefetchOnHover` | `(selector: string, url: string, delayMs?: i32) => () => void` | Pre-carrega preditivamente recursos de links ao passar o mouse para zerar latencia. |

## Tratamento de Resultados JSON

Todos os helpers HTTP (`fetchJson`, `postJson`, `putJson`, `patchJson`, `deleteJson` e `fetchText`) são cumpridos com `Ok(value)` em caso de sucesso ou `Err(WebError)` em caso de falha de requisição, status HTTP, cancelamento, serialização ou leitura do corpo. Trate o erro com `onfail`; o tipo genérico descreve o formato JSON esperado, mas não faz validação de esquema em runtime.

```tyrus
import { WebError, fetchJson, signal } from "tyrus:web";

interface Post {
    id: usize;
    title: string;
}

async function loadPosts(): Promise<void> {
    let [failureCode, setFailureCode] = signal<string>("");
    const posts: Post[] = await fetchJson<Post[]>("/api/posts") onfail {
        setFailureCode(posts.code);
        return;
    };
}
```

`WebError.code` é estável e pode ser usado em lógica do programa. Os prefixos são `FETCH`, `POST`, `PUT`, `PATCH`, `DELETE` e `TEXT`; cada método usa códigos de requisição, HTTP e leitura apropriados, e os métodos com corpo também podem retornar `*_SERIALIZE`.
