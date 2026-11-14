---
title: tyrus:web
description: Primitivas para aplicações web reativas, montagem no DOM e roteamento.
---

# tyrus:web

`tyrus:web` fornece as primitivas essenciais para a criação de aplicações de página única (SPA) reativas no Tyrus. Ele inclui reatividade fina baseada em sinais, desaçucaramento automático para Virtual DOM com sintaxe nativa JSX/HTML, CSS com escopo por componente, roteador SPA declarativo e integração com WebAssembly.

## Importações

<SignatureBlock label="Importações">import { EventTarget, FormEvent, Link, NavLink, Outlet, Route, Router, Routes, VNode, WebError, computed, effect, loadWasm, mount, navigate, onCleanup, onMount, rawHtml, signal, useLocation, useParams } from "tyrus:web";</SignatureBlock>

## Itens Exportados

| Item | Assinatura | Finalidade |
|------|------------|------------|
| [`signal`](./signal.md) | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Cria um contêiner de estado reativo granular. |
| [`computed`](./computed.md) | `<T>(fn: () => T) => Signal<T>` | Cria um valor reativo derivado com rastreamento automático de dependências. |
| [`effect`](./effect.md) | `(fn: () => void \| (() => void)) => void` | Executa um efeito colateral que reage a alterações de sinais. |
| [`onMount`](./lifecycle.md) | `<T>(fn: () => T) => void` | Agenda um callback de ciclo de vida para rodar após a montagem no DOM. |
| [`onCleanup`](./lifecycle.md) | `(fn: () => void) => void` | Registra uma rotina de descarte para limpeza do escopo reativo. |
| [`mount`](./mount.md) | `(selector: string, root: VNode) => void` | Monta uma árvore de componentes virtual DOM em um elemento do navegador. |
| [`rawHtml`](./raw-html.md) | `(html: string) => VNode` | Produz um nó de virtual DOM com HTML não escapado. |
| [`Router`](./router.md) | `(props: any, ...children: VNode[]) => VNode` | Contêiner de roteamento que rastreia navegações do navegador. |
| [`Routes`](./router.md) | `(props: any, ...children: VNode[]) => VNode` | Comutador reativo que atualiza cirurgicamente a visão ativa. |
| [`Route`](./route.md) | `(props: RouteProps) => VNode` | Declara um padrão de caminho de URL e seu componente associado. |
| [`Link`](./link.md) | `(props: LinkProps, ...children: VNode[]) => VNode` | Link de navegação no cliente sem recarregamento de página. |
| [`NavLink`](./link.md) | `(props: NavLinkProps, ...children: VNode[]) => VNode` | Link reativo que alterna automaticamente a classe CSS ativa. |
| [`Outlet`](./outlet.md) | `() => VNode` | Espaço reservado para renderização de rotas filhas em layouts persistentes. |
| [`navigate`](./navigate.md) | `(to: string) => void` | Dispara transições de rota no cliente via código. |
| [`useParams`](./router-hooks.md) | `() => Signal<any>` | Retorna um sinal reativo com os parâmetros extraídos da rota ativa. |
| [`useLocation`](./router-hooks.md) | `() => LocationInfo` | Retorna acessores para caminho atual, busca e hash da URL. |
| [`loadWasm`](./wasm.md) | `(url: string) => Promise<unknown>` | Carrega e instancia módulos WebAssembly com funções exportadas limpas. |

## Conceitos Principais

- [CSS com Escopo](./scoped-css.md): estilização de componentes sem configuração usando arquivos `.css` companheiros.
- [WebAssembly](./wasm.md): compile e execute módulos `.wasm` de alto desempenho diretamente de `src/wasm/`.
- [Virtual DOM (`VNode`)](./vnode.md): representação de nós virtuais com inferência automática de tipo pelo compilador.
- [Tipos e Erros](./types.md): interfaces estruturadas para propriedades de rota, links e erros.
