---
title: tyrus:web
description: Primitivas reativas para aplicações web frontend e montagem no DOM.
---

# tyrus:web

`tyrus:web` fornece as primitivas essenciais para construir aplicações web reativas em Tyrus. Ele inclui reatividade granular através de signals, templates de Virtual DOM com sintaxe nativa JSX/HTML e montagem no DOM do navegador.

Ao compilar com o alvo web (`"target": "web"` no `tyrus.json`), o compilador reduz elementos JSX e HTML diretamente a estruturas leves de [`VNode`](./vnode.md).

## Imports

<SignatureBlock label="Imports">import { VNode, WebError, computed, effect, mount, rawHtml, signal } from "tyrus:web";</SignatureBlock>

## Funções

| Item | Assinatura | Finalidade |
|------|------------|------------|
| `mount` | `(selector: string, root: VNode) => void` | Monta uma árvore de componentes no elemento do DOM correspondente ao seletor. |
| `signal` | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Cria um estado reativo granular com getter e setter. |
| `computed` | `<T>(fn: () => T) => Signal<T>` | Cria um valor reativo derivado que se atualiza automaticamente quando dependências mudam. |
| `effect` | `(fn: () => void) => void` | Executa uma função com efeitos colaterais que rastreia signals e reexecuta quando eles mudam. |
| `rawHtml` | `(html: string) => VNode` | Produz um VNode a partir de HTML bruto sem escape automático. |

## Virtual DOM e Templates

O Tyrus integra a sintaxe HTML e JSX diretamente no compilador. Componentes de função retornam [`VNode`](./vnode.md), que representa um elemento, texto ou fragmento no Virtual DOM:

- **Tags**: Nomes em minúsculas (`<div>`, `<main>`, `<button>`) criam elementos HTML padrão. Nomes em PascalCase (`<Counter />`, `<App />`) chamam funções de componentes.
- **Atributos**: Literais de texto (`class="card"`) e expressões dinâmicas (`id={props.id}`) vinculam atributos e manipuladores de eventos.
- **Fragmentos**: `<>...</>` agrupa elementos irmãos sem introduzir um elemento DOM adicional como invólucro.
- **Interpolação**: `{expr}` insere valores de forma segura com escape automático de texto.

## Tipos

| Tipo | Descrição |
|------|-----------|
| [`VNode`](./vnode.md) | Nó opaco do Virtual DOM gerado por elementos JSX e helpers web. |
| [`WebError`](./types.md#weberror) | Erro estruturado retornado ou lançado em operações de runtime web. |

## Exemplo

<!-- @include: ../../../.fragments/modules/web/index/example.md -->
