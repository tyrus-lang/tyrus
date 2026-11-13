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

O Tyrus integra a sintaxe HTML e JSX diretamente no compilador. Componentes de função que retornam elementos JSX ou HTML têm seu tipo de retorno inferido automaticamente como [`VNode`](./vnode.md). Não é necessário importar `VNode` nem declarar a anotação `: VNode` na assinatura dos componentes:

- **Inferência Automática de Tipo**: o compilador infere `VNode` para qualquer função que retorne elementos JSX ou fragmentos, mantendo as assinaturas dos componentes enxutas e idiomáticas.
- **Tags**: Nomes em minúsculas (`<div>`, `<main>`, `<button>`) criam elementos HTML padrão. Nomes em PascalCase (`<Counter />`, `<App />`) chamam funções de componentes.
- **Atributos**: Literais de texto (`class="card"`) e expressões dinâmicas (`id={props.id}`) vinculam atributos e manipuladores de eventos.
- **Fragmentos**: `<>...</>` agrupa elementos irmãos sem introduzir um elemento DOM adicional como invólucro.
- **Interpolação**: `{expr}` insere valores de forma segura com escape automático de texto.

## Scoped CSS Co-located

O Tyrus Web aplica escopo automático aos estilos dos componentes sem necessidade de configuração:

- **Convenção de Arquivos Irmãos**: colocar um arquivo `.css` ao lado de um componente `.tyr` com o mesmo nome (por exemplo, `src/components/Header.css` ao lado de `src/components/Header.tyr`) emparelha os dois automaticamente.
- **Zero Imports**: você não precisa escrever `@import` em `style.css` nem importar manualmente o `.css` dentro do `.tyr`.
- **Prevenção de Colisões**: o compilador adiciona o atributo `data-tyr="<Componente>"` nos elementos HTML nativos e transforma os seletores (por exemplo, `.nav-item` vira `[data-tyr="Header"] .nav-item, [data-tyr="Header"].nav-item`), garantindo que regras de um componente nunca vazem para outros.
- **Build Consolidado**: durante `tyrus build`, os estilos dos componentes são agrupados em `target/web/app.css` e injetados dinamicamente no `<head>` do documento.

## Props Reativas e Atributos Dinâmicos

- **Props como Getters Reativos**: ao passar expressões dinâmicas ou signals para componentes filhos (`<Header currentRoute={route} />`), o compilador emite as propriedades como getters reativos (`get currentRoute() { return route(); }`).
- **Bindings DOM Granulares**: expressões em atributos de elementos nativos (como `class={props.currentRoute === "signal" ? "active" : ""}`) são envolvidas em acessores reativos, permitindo atualizações cirúrgicas no DOM sem re-renderizar a árvore inteira.

## Tipos

| Tipo | Descrição |
|------|-----------|
| [`VNode`](./vnode.md) | Nó opaco do Virtual DOM gerado por elementos JSX e helpers web. |
| [`WebError`](./types.md#weberror) | Erro estruturado retornado ou lançado em operações de runtime web. |

## Exemplo

<!-- @include: ../../../.fragments/modules/web/index/example.md -->
