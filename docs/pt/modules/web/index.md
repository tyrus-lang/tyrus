---
title: tyrus:web
description: Primitivas reativas para aplicações web frontend e montagem no DOM.
---

# tyrus:web

`tyrus:web` fornece as primitivas essenciais para construir aplicações web reativas em Tyrus. Ele inclui reatividade granular através de signals, templates de Virtual DOM com sintaxe nativa JSX/HTML e montagem no DOM do navegador.

Ao compilar com o alvo web (`"target": "web"` no `tyrus.json`), o compilador reduz elementos JSX e HTML diretamente a estruturas leves de [`VNode`](./vnode.md).

## Imports

<SignatureBlock label="Imports">import { Link, NavLink, Outlet, Route, Router, Routes, VNode, WebError, computed, effect, loadWasm, mount, navigate, rawHtml, signal, useLocation, useParams } from "tyrus:web";</SignatureBlock>

## Funções e Componentes

| Item | Assinatura | Finalidade |
|------|------------|------------|
| `mount` | `(selector: string, root: VNode) => void` | Monta uma árvore de componentes no elemento do DOM correspondente ao seletor. |
| `signal` | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Cria um estado reativo granular com getter e setter. |
| `computed` | `<T>(fn: () => T) => Signal<T>` | Cria um valor reativo derivado que se atualiza automaticamente quando dependências mudam. |
| `effect` | `(fn: () => void) => void` | Executa uma função com efeitos colaterais que rastreia signals e reexecuta quando eles mudam. |
| `rawHtml` | `(html: string) => VNode` | Produz um VNode a partir de HTML bruto sem escape automático. |
| `Router` | `(props: any, ...children: VNode[]) => VNode` | Contêiner raiz do roteador que escuta eventos de navegação do navegador. |
| `Routes` | `(props: any, ...children: VNode[]) => VNode` | Seletor reativo de rotas que substitui cirurgicamente a exibição ativa. |
| `Route` | `(props: RouteProps) => VNode` | Mapeia um padrão de caminho de URL para um componente. |
| `Link` | `(props: LinkProps, ...children: VNode[]) => VNode` | Renderiza link `<a>` com navegação SPA sem recarregamento da página. |
| `NavLink` | `(props: NavLinkProps, ...children: VNode[]) => VNode` | Link reativo que aplica automaticamente a classe `active` quando selecionado. |
| `Outlet` | `() => VNode` | Ponto de inserção para páginas filhas em layouts persistentes. |
| `navigate` | `(to: string) => void` | Executa navegação programática no cliente. |
| `useParams` | `() => any` | Retorna signal reativo com parâmetros extraídos da rota ativa (como `:id`). |
| `useLocation` | `() => any` | Retorna signals reativos de pathname, search query e hash. |
| `loadWasm` | `<T = any>(url: string) => Promise<T>` | Carrega e instancia módulo WebAssembly retornando exportações limpas e tipadas. |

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

## Router SPA Declarativo

O `tyrus:web` inclui um roteador de cliente baseado em signals inspirado em arquiteturas reativas modernas:

- **Roteamento Guiado por Signals**: o estado do roteador é mantido por um signal reativo `currentPath`. Componentes de layout como `<Header>` permanecem montados entre trocas de página; apenas a rota ativa é substituída cirurgicamente.
- **`<Router>` e `<Routes>`**: envolva sua árvore no `<Router>` e declare as ramificações dentro de `<Routes>`.
- **`<Route path="..." component={...} />`**: mapeia caminhos exatos (`/signal`), curingas (`*`) ou rotas parametrizadas (`/user/:id`).
- **`<NavLink to="...">` vs `<Link to="...">`**: `<Link>` intercepta cliques para navegação SPA sem recarregar a tela. `<NavLink>` adicionalmente escuta o signal de rota e alterna dinamicamente a classe CSS `active`.
- **`navigate(path)` e `useParams()`**: utilitário para navegação imperativa e leitura tipada de parâmetros de rota.

## Módulos WebAssembly (`src/wasm/`)

O Tyrus automatiza o desenvolvimento com WebAssembly em projetos web:

- **Descoberta Automática de Diretório**: qualquer arquivo `.tyr` posicionado dentro de `src/wasm/` (como `src/wasm/math.tyr`) é detectado automaticamente pelo `tyrus build`.
- **Separação Limpa de Saída**: binários nativos `.wasm` são compilados diretamente para `public/wasm/<modulo>.wasm`, mantendo a pasta `src/wasm/` contendo apenas código-fonte puro.
- **Compilação Nativa para WASM**: compila o código-fonte usando o backend LLVM WebAssembly nativo do Tyrus diretamente para binários `.wasm`, sem ferramentas externas ou scripts manuais.
- **Helper `loadWasm(url)`**: função de runtime embutida que faz o fetch, instanciação, tratamento de panic e expõe as funções exportadas limpas e tipadas. Aceita o nome simples do módulo (`loadWasm("math")`) ou caminho explícito (`loadWasm("./public/wasm/math.wasm")`).

## Distribuição para Produção (`dist/`)

Executar `tyrus build` gera uma pasta de distribuição autocontida em `dist/`:

- **HTML Limpo**: `dist/index.html` referencia bundles relativos diretos (`./app.css` e `./app.js`) sem qualquer menção a pastas internas de `target/`.
- **CSS Consolidado**: unifica estilos globais (`style.css`) e estilos escopados de componentes (`[data-tyr="..."]`) em `dist/app.css`.
- **Assets Estáticos Estruturados**: copia integralmente a pasta `public/` para `dist/public/`, preservando a organização dos assets (`dist/public/wasm/<modulo>.wasm`, `dist/public/favicon.png`, `dist/public/tyrus-logo.png`) sem poluir a raiz de `dist/`.

## Tipos

| Tipo | Descrição |
|------|-----------|
| [`VNode`](./vnode.md) | Nó opaco do Virtual DOM gerado por elementos JSX e helpers web. |
| [`WebError`](./types.md#weberror) | Erro estruturado retornado ou lançado em operações de runtime web. |
| `RouteProps` | Propriedades de declaração de rota: `{ path: string, component?: unknown }`. |
| `LinkProps` | Propriedades de links de cliente: `{ to: string, class?: string }`. |
| `NavLinkProps` | Propriedades de links reativos: `{ to: string, class?: string, activeClass?: string }`. |

## Exemplo

<!-- @include: ../../../.fragments/modules/web/index/example.md -->
