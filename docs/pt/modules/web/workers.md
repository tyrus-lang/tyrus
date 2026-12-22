---
title: Workers e Mensagens
description: Execute trabalho em workers em segundo plano e envie mensagens entre abas no tyrus:web.
---

# Workers e Mensagens

Estas funções tiram trabalho da thread da página e levam mensagens entre abas da mesma origem.

## Funções

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `createWorker` | `(scriptUrl: string, onMessage: (msg: string) => void) => (data: string) => void` | Cria uma thread dedicada de Web Worker e retorna a funcao postMessage. |
| `runWorkerTask` | `(workerScriptUrl: string, payloadJson: string) => Promise<Result<string, WebError>>` | Despacha uma computação para um Web Worker dedicado e retorna o resultado JSON ou um erro estruturado do worker. |
| `createWorkerPool` | `(workerScriptUrl: string, poolSize?: i32) => (taskPayload: string) => Promise<Result<string, WebError>>` | Gerencia um pool round-robin de Web Workers reutilizáveis; falhas das tarefas são resolvidas como `Err(WebError)`. |
| `createWorkerTaskQueue` | `(workerUrl: string, concurrency?: i32) => (taskPayload: string) => Promise<Result<string, WebError>>` | Despacha tarefas paralelas por Web Workers e comunica falhas com `Result`. |
| `createSharedWorker` | `(scriptUrl: string, onMessage: (msg: string) => void) => (msg: string) => void` | Conecta a thread de worker compartilhado acessivel entre multiplas abas ou janelas. |
| `broadcastPost` | `(channel: string, message: string) => void` | Transmite uma mensagem para todas as abas no canal especificado. |
| `broadcastSubscribe` | `(channel: string, handler: (message: string) => void) => () => void` | Inscreve-se para mensagens em um canal de broadcast com descarte automático. |
| `createBroadcastChannel` | `(channelName: string, onMessage: (msg: string) => void) => (msg: string) => void` | Estabelece canal de comunicacao entre abas transmitindo mensagens na mesma origem. |
