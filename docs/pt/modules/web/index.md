---
title: tyrus:web
description: Primitivas para aplicações web reativas, montagem no DOM e roteamento.
---

# tyrus:web

`tyrus:web` fornece as primitivas essenciais para a criação de aplicações de página única (SPA) reativas no Tyrus. Ele inclui reatividade fina baseada em sinais, desaçucaramento automático para Virtual DOM com sintaxe nativa JSX/HTML, CSS com escopo por componente, roteador SPA declarativo e integração com WebAssembly.

## Importações

<SignatureBlock label="Importações">import { ErrorBoundary, ErrorBoundaryProps, EventTarget, For, ForProps, FormEvent, KeyboardEvent, Link, LinkProps, Match, MatchProps, MouseEvent, NavLink, NavLinkProps, Outlet, Portal, PortalProps, Route, RouteProps, Router, Routes, Show, ShowProps, Switch, SwitchProps, VNode, WebError, batch, clearInterval, clearStorage, clearTimeout, computed, effect, fetchJson, getStorageItem, loadWasm, location, mount, navigate, onCleanup, onMount, params, postJson, rawHtml, removeStorageItem, renderToString, resource, setInterval, setStorageItem, setTimeout, setTitle, signal, startTransition, Suspense, SuspenseProps, transition, untrack } from "tyrus:web";</SignatureBlock>

## Itens Exportados

| Item | Assinatura | Finalidade |
|------|------------|------------|
| [`signal`](./signal.md) | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Cria um contêiner de estado reativo granular. |
| [`computed`](./computed.md) | `<T>(fn: () => T) => Signal<T>` | Cria um valor reativo derivado com rastreamento automático de dependências. |
| [`effect`](./effect.md) | `(fn: () => void \| (() => void)) => void` | Executa um efeito colateral que reage a alterações de sinais. |
| [`batch`](./signal.md) | `<T>(fn: () => T) => T` | Suprime notificações intermediárias e aplica atualizações de sinais em lote. |
| [`untrack`](./signal.md#untrack) | `<T>(fn: () => T) => T` | Executa uma função lendo sinais sem registrar dependências no escopo reativo chamador. |
| [`createRoot`](./signal.md#createroot) | `<T>(fn: (dispose: () => void) => T) => T` | Cria uma raiz de computacao isolada com callback de descarte manual. |
| [`Show`](./types.md#showprops) | `(props: ShowProps) => VNode` | Renderização condicional declarativa sem desmontar toda a árvore. |
| [`For`](./types.md#forprops) | `(props: ForProps) => VNode` | Renderização de listas reativas com mapeamento item a item e fallback. |
| [`Switch`](./types.md#switchprops) | `(props?: SwitchProps) => VNode` | Contêiner condicional exclusivo que renderiza a primeira ramificação verdadeira. |
| [`Match`](./types.md#matchprops) | `(props: MatchProps) => VNode` | Ramo condicional avaliado sequencialmente dentro de `<Switch>`. |
| [`ErrorBoundary`](./error-boundary.md) | `(props: ErrorBoundaryProps) => VNode` | Captura exceções em subárvores de componentes e exibe interface de contingência. |
| [`Suspense`](./suspense.md) | `(props: SuspenseProps) => VNode` | Coordena recursos assíncronos e renderiza interface de fallback durante o carregamento. |
| [`resource`](./suspense.md) | `<T>(fetcher: () => Promise<T>) => [Resource<T>, () => void]` | Cria um recurso de dados reativo assíncrono com estados de carregamento e erro. |
| [`transition`](./transitions.md) | `() => [() => boolean, (fn: () => void) => void]` | Coordena transições de interface sem bloqueio com sinal de pendência local. |
| [`startTransition`](./transitions.md) | `(fn: () => void) => void` | Marca atualizações de estado dentro do callback como transições adiadas. |
| [`renderToString`](./ssr.md) | `(vnode: VNode) => string` | Renderiza uma árvore de componentes virtual DOM para uma string HTML estática. |
| [`Portal`](./portal.md) | `(props?: PortalProps, ...children: VNode[]) => VNode` | Monta nós de virtual DOM em um elemento DOM de destino ou no document.body. |
| [`Dynamic`](./dynamic.md) | `(props: DynamicProps, ...children: VNode[]) => VNode` | Renderiza um componente ou tag decidido dinamicamente em tempo de execucao. |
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
| [`params`](./router-primitives.md) | `() => Signal<any>` | Retorna um sinal reativo com os parâmetros extraídos da rota ativa. |
| [`location`](./router-primitives.md) | `() => LocationInfo` | Retorna acessores para caminho atual, busca e hash da URL. |
| [`fetchJson`](./index.md) | `<T>(url: string) => Promise<T>` | Executa requisição HTTP GET no navegador e parseia a resposta como JSON. |
| [`postJson`](./index.md) | `<T>(url: string, body: unknown) => Promise<T>` | Executa requisição HTTP POST com corpo JSON e parseia o retorno. |
| [`setTitle`](./lifecycle.md) | `(title: string) => void` | Atualiza o título da aba do documento no navegador. |
| [`getStorageItem`](./lifecycle.md) | `(key: string) => string?` | Lê uma chave do localStorage do navegador. |
| [`setStorageItem`](./lifecycle.md) | `(key: string, value: string) => void` | Salva um par chave-valor no localStorage do navegador. |
| [`removeStorageItem`](./lifecycle.md) | `(key: string) => void` | Remove um item do localStorage do navegador. |
| [`clearStorage`](./lifecycle.md) | `() => void` | Limpa todos os dados armazenados no localStorage. |
| [`getSessionItem`](./lifecycle.md) | `(key: string) => string?` | Lê uma chave do sessionStorage do navegador. |
| [`setSessionItem`](./lifecycle.md) | `(key: string, value: string) => void` | Salva um par chave-valor no sessionStorage do navegador. |
| [`removeSessionItem`](./lifecycle.md) | `(key: string) => void` | Remove um item do sessionStorage do navegador. |
| [`clearSession`](./lifecycle.md) | `() => void` | Limpa todos os dados armazenados no sessionStorage. |
| [`getCookie`](./lifecycle.md) | `(name: string) => string?` | Lê o valor de um cookie a partir de document.cookie. |
| [`setCookie`](./lifecycle.md) | `(name: string, value: string) => void` | Grava um cookie em document.cookie. |
| [`removeCookie`](./lifecycle.md) | `(name: string) => void` | Remove um cookie de document.cookie. |
| [`clipboardWriteText`](./lifecycle.md) | `(text: string) => Promise<void>` | Escreve texto de forma assíncrona na área de transferência. |
| [`clipboardReadText`](./lifecycle.md) | `() => Promise<string>` | Lê texto de forma assíncrona da área de transferência. |
| [`requestAnimationFrame`](./lifecycle.md) | `(fn: () => void) => i32` | Agenda retorno de chamada antes da próxima repintura. |
| [`cancelAnimationFrame`](./lifecycle.md) | `(id: i32) => void` | Cancela uma requisição de quadro de animação. |
| [`performanceNow`](./lifecycle.md) | `() => f64` | Retorna carimbo de data/hora de alta resolução em milissegundos. |
| [`scrollTo`](./lifecycle.md) | `(x: i32, y: i32) => void` | Rola a janela até coordenadas específicas. |
| [`scrollBy`](./lifecycle.md) | `(x: i32, y: i32) => void` | Desloca a rolagem da janela pelo valor fornecido. |
| [`isOnline`](./lifecycle.md) | `() => boolean` | Retorna true se o navegador possuir conectividade com a rede. |
| [`vibrate`](./lifecycle.md) | `(durationMs: i32) => boolean` | Aciona vibração no dispositivo quando suportado. |
| [`loadWasm`](./wasm.md) | `(url: string) => Promise<unknown>` | Carrega e instancia módulos WebAssembly com funções exportadas limpas. |

## Conceitos Principais

- [CSS com Escopo](./scoped-css.md): estilização de componentes sem configuração usando arquivos `.css` companheiros.
- [WebAssembly](./wasm.md): compile e execute módulos `.wasm` de alto desempenho diretamente de `src/wasm/`.
- [Virtual DOM (`VNode`)](./vnode.md): representação de nós virtuais com inferência automática de tipo pelo compilador.
- [Tipos e Erros](./types.md): interfaces estruturadas para propriedades de rota, links e erros.
