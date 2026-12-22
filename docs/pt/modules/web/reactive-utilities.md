---
title: Utilitários Reativos
description: Agrupe e desrastreie leituras, crie owners, observe valores, mantenha histórico e snapshots de sinais e construa máquinas de estado e stores no tyrus:web.
---

# Utilitários Reativos

Estas funções se apoiam em [`signal`](./signal.md), [`computed`](./computed.md) e [`effect`](./effect.md). `createSignal`, `createMemo` e `createEffect` são outros nomes para essas três.

## Funções

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `batch` | `<T>(fn: () => T) => T` | Suprime notificações intermediárias e aplica atualizações de sinais em lote. |
| `untrack` | `<T>(fn: () => T) => T` | Executa uma função lendo sinais sem registrar dependências no escopo reativo chamador. |
| `createRoot` | `<T>(fn: (dispose: () => void, registerCleanup: (cleanup: () => void) => void) => T) => T` | Cria uma raiz de computação isolada com descarte e registro de limpezas vinculadas ao owner. |
| `setSignalValue` | `<T>(setter: (value: T) => void, value: T) => void` | Armazena diretamente um valor que seja função, sem interpretá-lo como atualizador. |
| `createSignal` | `<T>(initial: T) => [Signal<T>, (value: T \| ((current: T) => T)) => void]` | Alias canonico para criacao de sinal de estado. |
| `createMemo` | `<T>(fn: () => T) => Signal<T>` | Alias canonico para sinal computado derivado. |
| `createEffect` | `(fn: () => void \| (() => void)) => void` | Alias canonico para execucao de efeito reativo. |
| `watch` | `<T>(accessor: () => T, callback: (current: T, prev: T) => void) => () => void` | Observa uma computacao reativa e dispara um callback com valores anterior e atual. |
| `createPrevious` | `<T>(accessor: () => T) => () => T?` | Cria um acessor reativo que retorna o valor anterior de um sinal ou computacao. |
| `createSignalHistory` | `<T>(initial: T, capacity?: i32) => [T, (val: T) => void, () => void, () => void, () => boolean, () => boolean]` | Fornece rastreamento de estado com historico nativo de desfazer e refazer para sinais. |
| `serializeSignalSnapshot` | `() => string` | Serializa o estado de todos os sinais reativos registrados em string JSON portatil. |
| `restoreSignalSnapshot` | `(snapshotJson: string) => void` | Restaura valores de sinais reativos a partir de snapshot JSON anterior de modo atomico. |
| `createMachine` | `(configJson: string) => (event: string) => string` | Cria maquina de estados finitos declarativa com sinais e transicoes. |
| `createSyncedStore` | `(key: string, initialJson: string, onSync: (data: string) => void) => (data: string) => void` | Inicializa com o valor persistido ou `initialJson`, sincroniza atualizações via BroadcastChannel com o evento `storage` como alternativa e libera os listeners e canais associados ao owner no descarte. |
| `createContext` | `<T>(defaultValue: T) => [() => T, (value: T) => void]` | Cria um getter e setter reativos para um valor, com base em um signal. Não fornece provedores e consumidores associados à árvore de componentes. |
| `createStore` | `<T>(initialValue: T) => [T, (value: T) => void]` | Cria um proxy reativo para objeto ou array. Leituras aninhadas são rastreadas, e mutações aninhadas notificam as computações ativas; o setter aplica uma atualização superficial. |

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
