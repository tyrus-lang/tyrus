---
title: Armazenamento
description: Guarde dados no local storage, no session storage, em cookies, no IndexedDB e na Cache API no tyrus:web.
---

# Armazenamento

Estas funções guardam dados no navegador entre renderizações e visitas. Leituras retornam ausência quando a entrada não existe ou o armazenamento não está disponível.

## Funções

| Função | Assinatura | Descrição |
|--------|------------|-----------|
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
| `createCookieStore` | `(cookieName: string) => (action: string, value?: string, maxAgeSecs?: i32) => string` | Fornece um acessor de cookie com nomes e valores codificados em percentuais; `has` retorna a string `true` ou `false`, e valores armazenados malformados retornam uma string vazia. |
| `createLocalStorageStore` | `(key: string, initialValue: string) => (action: string, val?: string) => string` | Cria acessor reativo de local storage com acoes get, set, delete e clear. |
| `createSessionStorageStore` | `(key: string, initialValue: string) => (action: string, val?: string) => string` | Cria acessor reativo de session storage com acoes get, set, delete e clear. |
| `idbSet` | `(key: string, value: string) => Promise<Result<boolean, WebError>>` | Armazena um par de strings na loja compartilhada `tyrus_storage_db/keyval` e retorna erros estruturados em caso de falha. |
| `idbGet` | `(key: string) => Promise<Result<string, WebError>>` | Recupera um valor da loja compartilhada `tyrus_storage_db/keyval`; uma chave ausente resulta em uma string vazia. |
| `idbDelete` | `(key: string) => Promise<Result<boolean, WebError>>` | Remove uma entrada da loja compartilhada `tyrus_storage_db/keyval` e retorna erros estruturados em caso de falha. |
| `idbClear` | `() => Promise<Result<boolean, WebError>>` | Limpa a loja compartilhada `tyrus_storage_db/keyval` e retorna erros estruturados em caso de falha. |
| `idbGetAllKeys` | `() => Promise<Result<string[], WebError>>` | Recupera todas as chaves da loja compartilhada `tyrus_storage_db/keyval` ou retorna um erro estruturado. |
| `idbCount` | `() => Promise<Result<i32, WebError>>` | Conta os registros na loja compartilhada `tyrus_storage_db/keyval` ou retorna um erro estruturado. |
| `createIndexedDbClient` | `(dbName: string, storeName: string) => (action: string, key?: string, value?: string) => Promise<Result<string, WebError>>` | Cliente chave-valor assíncrono do IndexedDB; leituras e mutações bem-sucedidas retornam `Ok`, inclusive `Ok("")` quando não há valor, enquanto configuração ou ação inválida e falhas do navegador retornam `Err` estruturado; ele cria uma store ausente atualizando a versão do banco, fecha cada conexão de transação e tenta novamente conflitos de versão causados por atualizações concorrentes. |
| `cachePut` | `(cacheName: string, url: string, content: string) => Promise<Result<boolean, WebError>>` | Armazena texto no Cache Storage e retorna erros estruturados de suporte, segurança e gravação. |
| `cacheMatch` | `(cacheName: string, url: string) => Promise<Result<string, WebError>>` | Lê texto do Cache Storage; uma entrada ausente é resolvida como string vazia e falhas do navegador são estruturadas. |
| `cacheDelete` | `(cacheName: string, url: string) => Promise<Result<boolean, WebError>>` | Remove uma entrada do Cache Storage; uma entrada ausente resolve como `false` e falhas do navegador são estruturadas. |
| `getStorageEstimate` | `() => Promise<Result<StorageEstimate, WebError>>` | Consulta cota e uso via StorageManager e informa navegadores sem suporte, contextos inseguros e falhas da operação por meio de `WebError`. |
| `isStoragePersisted` | `() => Promise<Result<boolean, WebError>>` | Verifica se o armazenamento persistente foi concedido ao site. |
| `requestStoragePersistence` | `() => Promise<Result<boolean, WebError>>` | Solicita persistencia permanente de dados contra descarte automatico. |
| `isIndexedDbSupported` | `() => boolean` | Verifica se o sistema de banco de dados do cliente IndexedDB esta disponivel. |
| `isLocalStorageSupported` | `() => boolean` | Verifica se o localStorage persistente esta acessivel sem restricoes de seguranca. |
| `isSessionStorageSupported` | `() => boolean` | Verifica se o sessionStorage vinculado a aba esta acessivel. |
