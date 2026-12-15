---
title: tyrus:web
description: Primitivas para aplicações web reativas, montagem no DOM e roteamento.
---

# tyrus:web

`tyrus:web` fornece as primitivas essenciais para a criação de aplicações de página única (SPA) reativas no Tyrus. Ele inclui reatividade fina baseada em sinais, desaçucaramento automático para Virtual DOM com sintaxe nativa JSX/HTML, CSS com escopo por componente, roteador SPA declarativo e integração com WebAssembly.

## Importações

<SignatureBlock label="Importações">import { ErrorBoundary, ErrorBoundaryProps, DragEvent, EventTarget, FocusEvent, For, ForProps, VirtualFor, VirtualForProps, FormEvent, KeyboardEvent, Link, LinkProps, Match, MatchProps, MouseEvent, NavLink, NavLinkProps, Outlet, Portal, PortalProps, Route, RouteProps, Router, Routes, Show, ShowProps, Switch, SwitchProps, SafeHtml, WebError, batch, clearInterval, clearStorage, clearTimeout, copyElementText, clipboardWriteBlob, copyToClipboard, escapeHtmlToSafeHtml, computed, createTask, effect, fetchJson, fetchText, getStorageItem, loadWasm, location, mount, navigate, onCleanup, onMount, onOnlineChange, params, patchJson, queryPermission, postJson, putJson, deleteJson, unsafeRawHtml, removeStorageItem, readFromClipboard, requestNotificationPermission, renderToString, resource, setInterval, setStorageItem, setTimeout, setTitle, setSignalValue, Signal, signal, startTransition, TouchEvent, Suspense, SuspenseProps, Task, TaskHandle, transition, untrack, windowScroll, windowSize } from "tyrus:web";</SignatureBlock>

## Itens Exportados

| Item | Assinatura | Finalidade |
|------|------------|------------|
| [`signal`](./signal.md) | `<T>(initial: T) => [Signal<T>, (value: T) => void]` | Cria um contêiner de estado reativo granular. |
| [`setSignalValue`](./signal.md#armazenar-funções-como-valores) | `<T>(setter: (value: T) => void, value: T) => void` | Armazena diretamente um valor que seja função, sem interpretá-lo como atualizador. |
| [`computed`](./computed.md) | `<T>(fn: () => T) => Signal<T>` | Cria um valor reativo derivado com rastreamento automático de dependências. |
| [`effect`](./effect.md) | `(fn: () => void \| (() => void)) => void` | Executa um efeito colateral que reage a alterações de sinais. |
| [`batch`](./signal.md) | `<T>(fn: () => T) => T` | Suprime notificações intermediárias e aplica atualizações de sinais em lote. |
| [`untrack`](./signal.md#untrack) | `<T>(fn: () => T) => T` | Executa uma função lendo sinais sem registrar dependências no escopo reativo chamador. |
| [`createRoot`](./signal.md#createroot) | `<T>(fn: (dispose: () => void, registerCleanup: (cleanup: () => void) => void) => T) => T` | Cria uma raiz de computação isolada com descarte e registro de limpezas vinculadas ao owner. |
| [`Show`](./types/showprops.md) | `(props: ShowProps) => VNode` | Renderização condicional declarativa sem desmontar toda a árvore. |
| [`For`](./for.md) | `(props: ForProps) => VNode` | Renderização de listas com reconciliação opcional por `keyBy`, escopos por item e fallback. |
| [`VirtualFor`](./virtual-for.md) | `(props: VirtualForProps) => VNode` | Renderiza uma janela de coleção keyed com altura fixa, margem adicional e contêiner acessível. |
| [`Switch`](./types/switchprops.md) | `(props?: SwitchProps) => VNode` | Contêiner condicional exclusivo que renderiza a primeira ramificação verdadeira. |
| [`Match`](./types/matchprops.md) | `(props: MatchProps) => VNode` | Ramo condicional avaliado sequencialmente dentro de `<Switch>`. |
| [`ErrorBoundary`](./error-boundary.md) | `(props: ErrorBoundaryProps) => VNode` | Captura falhas de renderização, efeitos, manipuladores de eventos e fetchers de recursos filhos e exibe interface de contingência. |
| [`Suspense`](./suspense.md) | `(props: SuspenseProps) => VNode` | Coordena recursos e Promises retornadas por manipuladores de eventos, effects e callbacks `onMount` descendentes. |
| [`Task`](./tasks.md) | (props: { task: TaskHandle<T, E>; autoRun?: boolean }) => VNode | Executa uma tarefa ligada ao owner e a cancela quando o owner do componente é descartado. |
| [Diagnósticos de acessibilidade](./accessibility.md) | Avisos do compilador e do Language Server | Verifica nomes acessíveis comuns, referências locais a IDs e alternativas de teclado para interações JSX. |
| [`resource`](./suspense.md) | `<T>(fetcher: (signal: unknown) => Promise<T>, initial?: T) => [Resource<T>, () => void]` | Cria um recurso de dados reativo assíncrono com estados pendente, sucesso, erro e cancelado, preserva o último valor durante a atualização e oferece cancelamento explícito. |
| [`createTask`](./tasks.md) | <T, E>(work: (signal: unknown) => Promise<Result<T, E>>, concurrency?: string) => TaskHandle<T, E> | Cria uma tarefa repetível com estados Result tipados e concorrência latest, parallel ou queue. |
| [`transition`](./transitions.md) | `() => [() => boolean, (fn: () => unknown) => Promise<void>]` | Acompanha tarefas sobrepostas com um sinal local de pendência. |
| [`startTransition`](./transitions.md) | `(fn: () => unknown) => Promise<void>` | Cede uma tarefa de timer do navegador antes do callback e acompanha tarefas sobrepostas globalmente. |
| [`renderToString`](./ssr.md) | `(vnode: VNode) => string` | Serializa sincronamente uma árvore do virtual DOM para HTML estático; não oferece tratamento de requisições do servidor nem hidratação. |
| [`Portal`](./portal.md) | `(props?: PortalProps, ...children: VNode[]) => VNode` | Monta nós de virtual DOM em um elemento DOM de destino ou no document.body. |
| [`Dynamic`](./dynamic.md) | `(props: DynamicProps, ...children: VNode[]) => VNode` | Renderiza um componente ou tag decidido dinamicamente em tempo de execucao. |
| [`onMount`](./lifecycle.md) | `<T>(fn: () => T) => void` | Agenda um callback de ciclo de vida para rodar após a montagem no DOM. |
| [`onOnlineChange`](./lifecycle.md) | `(callback: (online: boolean) => void) => () => void` | Assina mudanças de conectividade do navegador com listeners compartilhados e contexto do callback vinculado ao owner. |
| [Formulários](./forms.md) | `createForm` e `createFieldValidator` | Valores reativos, validação, campos repetidos de formulário e estado de envio. |
| [`onCleanup`](./lifecycle.md) | `(fn: () => void) => void` | Registra uma rotina de descarte para limpeza do escopo reativo. |
| [`mount`](./mount.md) | `(selector: string, root: VNode) => () => void` | Monta uma árvore de virtual DOM e retorna uma função idempotente para descartá-la. |
| [`unsafeRawHtml`](./raw-html.md) | `(html: SafeHtml) => VNode` | Produz um nó de virtual DOM com HTML não escapado a partir de um valor seguro opaco. |
| [`sanitizeHtml`](./raw-html.md) | `(html: string) => SafeHtml` | Sanitiza a marcação HTML e retorna o tipo opaco `SafeHtml`. |
| [`escapeHtmlToSafeHtml`](./raw-html.md) | `(text: string) => SafeHtml` | Escapa o texto e o retorna como `SafeHtml` opaco para a fronteira de HTML cru. |
| [`Router`](./router.md) | `(props: any, ...children: VNode[]) => VNode` | Contêiner de roteamento que rastreia navegações do navegador. |
| [`Routes`](./router.md) | `(props: any, ...children: VNode[]) => VNode` | Comutador reativo que atualiza cirurgicamente a visão ativa. |
| [`Route`](./route.md) | `(props: RouteProps) => VNode` | Declara um padrão de caminho de URL e seu componente associado. |
| [`Link`](./link.md) | `(props: LinkProps, ...children: VNode[]) => VNode` | Link de navegação no cliente sem recarregamento de página. |
| [`NavLink`](./link.md) | `(props: NavLinkProps, ...children: VNode[]) => VNode` | Link reativo que alterna automaticamente a classe CSS ativa. |
| [`Outlet`](./outlet.md) | `() => VNode` | Espaço reservado para renderização de rotas filhas em layouts persistentes. |
| [`navigate`](./navigate.md) | `(to: string) => void` | Dispara transições de rota no cliente via código. |
| [`params`](./router-primitives.md) | `() => Record<string, string>` | Retorna uma visão reativa dos parâmetros extraídos da rota ativa. |
| [`location`](./router-primitives.md) | `() => LocationInfo` | Retorna acessores para caminho atual, busca e hash da URL. |
| [`fetchJson`](./index.md) | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Executa uma requisição HTTP GET no navegador e retorna o JSON interpretado ou um erro estruturado. |
| [`postJson`](./index.md) | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Executa uma requisição HTTP POST com corpo JSON e retorna o JSON interpretado ou um erro estruturado. |
| `putJson` / `patchJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Executa uma requisição HTTP PUT ou PATCH e retorna o JSON interpretado ou um erro estruturado. |
| `deleteJson` | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Executa uma requisição HTTP DELETE e retorna o JSON interpretado ou um erro estruturado. |
| `fetchText` | `(url: string, signal?: unknown) => Promise<Result<string, WebError>>` | Executa uma requisição HTTP e retorna o texto ou um erro estruturado. |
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
| [`clipboardWriteText`](./lifecycle.md) | `(text: string) => Promise<Result<void, WebError>>` | Escreve texto na área de transferência e retorna erros estruturados do navegador. |
| [`clipboardReadText`](./lifecycle.md) | `() => Promise<Result<string, WebError>>` | Lê texto da área de transferência e retorna erros estruturados do navegador. |
| [`copyToClipboard`](./lifecycle.md) | `(text: string) => Promise<Result<boolean, WebError>>` | Grava texto na área de transferência e retorna erros estruturados para navegadores sem suporte, contexto inseguro, permissão negada, cancelamento ou falha da operação. |
| [`readFromClipboard`](./lifecycle.md) | `() => Promise<Result<string, WebError>>` | Lê texto da área de transferência e retorna erros estruturados para navegadores sem suporte, contexto inseguro, permissão negada, cancelamento ou falha da operação. |
| [`copyElementText`](./lifecycle.md) | `(selector: string) => Promise<Result<boolean, WebError>>` | Copia o texto de um elemento e retorna erros estruturados de seletor, segurança, permissão e navegador. |
| [`clipboardWriteBlob`](./lifecycle.md) | `(blobData: string, mimeType: string) => Promise<Result<boolean, WebError>>` | Escreve conteúdo rico na área de transferência e retorna erros estruturados de suporte, segurança, permissão e navegador. |
| [`requestAnimationFrame`](./lifecycle.md) | `(fn: () => void) => i32` | Agenda retorno de chamada antes da próxima repintura. |
| [`cancelAnimationFrame`](./lifecycle.md) | `(id: i32) => void` | Cancela uma requisição de quadro de animação. |
| [`performanceNow`](./lifecycle.md) | `() => f64` | Retorna carimbo de data/hora de alta resolução em milissegundos. |
| [`scrollTo`](./lifecycle.md) | `(x: i32, y: i32) => void` | Rola a janela até coordenadas específicas. |
| [`scrollBy`](./lifecycle.md) | `(x: i32, y: i32) => void` | Desloca a rolagem da janela pelo valor fornecido. |
| [`isOnline`](./lifecycle.md) | `() => boolean` | Retorna true se o navegador possuir conectividade com a rede. |
| [`vibrate`](./lifecycle.md) | `(durationMs: i32) => boolean` | Aciona vibração no dispositivo quando suportado. |
| [`prefersColorScheme`](./lifecycle.md) | `() => string` | Retorna o tema preferido do sistema operacional. |
| [`prefersReducedMotion`](./lifecycle.md) | `() => boolean` | Verifica se redução de movimento foi solicitada. |
| [`setCssVariable`](./lifecycle.md) | `(name: string, value: string) => void` | Define variável CSS na raiz do documento. |
| [`getCssVariable`](./lifecycle.md) | `(name: string) => string` | Lê valor computado de variável CSS. |
| [`requestFullscreen`](./lifecycle.md) | `() => Promise<Result<void, WebError>>` | Solicita o modo de tela cheia e informa API indisponível, contexto inseguro, cancelamento ou falha do navegador. |
| [`exitFullscreen`](./lifecycle.md) | `() => Promise<Result<void, WebError>>` | Encerra o modo de tela cheia e informa API indisponível ou falhas do navegador. |
| [`isFullscreen`](./lifecycle.md) | `() => boolean` | Retorna true se estiver em tela cheia. |
| [`requestIdleCallback`](./lifecycle.md) | `(fn: () => void) => i32` | Agenda tarefa em período ocioso da UI. |
| [`cancelIdleCallback`](./lifecycle.md) | `(id: i32) => void` | Cancela tarefa ociosa agendada. |
| [`speak`](./lifecycle.md) | `(text: string) => void` | Sintetiza voz a partir de texto. |
| [`cancelSpeech`](./lifecycle.md) | `() => void` | Interrompe reprodução de fala ativa. |
| [`share`](./lifecycle.md) | `(title: string, text: string, url: string) => Promise<Result<void, WebError>>` | Abre o compartilhamento nativo e retorna erros estruturados de suporte, contexto inseguro, cancelamento, permissão ou navegador. |
| [`canShare`](./lifecycle.md) | `() => boolean` | Verifica suporte a compartilhamento nativo. |
| [`requestNotificationPermission`](./lifecycle.md) | `() => Promise<Result<string, WebError>>` | Solicita permissão para notificações do sistema e informa falhas do navegador com códigos estáveis. |
| [`queryPermission`](./lifecycle.md) | `(name: string) => Promise<Result<string, WebError>>` | Consulta o estado de uma permissão do navegador e informa APIs incompatíveis ou falhas de consulta com códigos estáveis. |
| [`showNotification`](./lifecycle.md) | `(title: string, body: string) => void` | Exibe notificação no sistema operacional. |
| [`setAppBadge`](./lifecycle.md) | `(count: i32) => Promise<Result<void, WebError>>` | Define o indicador do ícone do aplicativo ou retorna erros estruturados de suporte, segurança e navegador. |
| [`clearAppBadge`](./lifecycle.md) | `() => Promise<Result<void, WebError>>` | Limpa o indicador do ícone do aplicativo ou retorna erros estruturados de suporte, segurança e navegador. |
| [`windowWidth`](./lifecycle.md) | `() => i32` | Retorna largura interna da janela em pixels. |
| [`windowHeight`](./lifecycle.md) | `() => i32` | Retorna altura interna da janela em pixels. |
| [`windowSize`](./lifecycle.md#dimensoes-reativas-da-janela) | `() => [() => i32, () => i32]` | Retorna largura e altura reativas da janela, compartilhando um listener de redimensionamento entre owners ativos. |
| [`windowScrollX`](./lifecycle.md) | `() => i32` | Retorna coordenada horizontal de rolagem da janela. |
| [`windowScrollY`](./lifecycle.md) | `() => i32` | Retorna coordenada vertical de rolagem da janela. |
| [`windowScroll`](./lifecycle.md#dimensoes-reativas-da-janela) | `() => [() => i32, () => i32]` | Retorna coordenadas reativas de rolagem horizontal e vertical, compartilhando um listener entre owners ativos. |
| [`getCurrentPosition`](./lifecycle.md) | `() => Promise<Result<GeoPosition, WebError>>` | Obtém a posição geográfica atual ou retorna um erro estruturado do navegador. |
| [`getBattery`](./lifecycle.md) | `() => Promise<Result<BatteryInfo, WebError>>` | Retorna o status da bateria ou um erro estruturado de suporte/leitura. |
| [`requestWakeLock`](./lifecycle.md) | `() => Promise<Result<boolean, WebError>>` | Solicita uma trava de tela e informa falhas de suporte, contexto inseguro, permissão ou cancelamento. |
| [`releaseWakeLock`](./lifecycle.md) | `() => Promise<Result<void, WebError>>` | Libera uma trava de tela ativa e informa falhas na liberação. |
| [`broadcastPost`](./lifecycle.md) | `(channel: string, message: string) => void` | Transmite mensagem entre abas do navegador. |
| [`broadcastSubscribe`](./lifecycle.md) | `(channel: string, handler: (message: string) => void) => () => void` | Inscreve-se em mensagens de broadcast entre abas. |
| [`registerServiceWorker`](./lifecycle.md) | `(scriptUrl: string) => Promise<Result<void, WebError>>` | Registra um Service Worker ou retorna um erro estruturado do navegador; o funcionamento offline depende da implementação do worker. |
| [`unregisterServiceWorker`](./lifecycle.md) | `() => Promise<Result<boolean, WebError>>` | Remove o registro do Service Worker e informa falhas de consulta ou remoção. |
| [`announce`](./lifecycle.md) | `(message: string) => void` | Injeta mensagem em região viva ARIA. |
| [`createIntersectionObserver`](./lifecycle.md) | `(selector: string, callback: (isIntersecting: boolean) => void) => () => void` | Observa intersecção de elemento no viewport. |
| [`createResizeObserver`](./lifecycle.md) | `(selector: string, callback: (width: i32, height: i32) => void) => () => void` | Observa alterações de tamanho de elemento. |
| [`loadWasm`](./wasm.md) | `<T>(url: string, imports?: unknown) => Promise<Result<T, WebError>>` | Carrega e instancia um módulo WebAssembly e retorna falhas recuperáveis como `WebError`. |

## Conceitos Principais

- [CSS com Escopo](./scoped-css.md): estilização de componentes sem configuração usando arquivos `.css` companheiros.
- [WebAssembly](./wasm.md): compile e execute módulos `.wasm` de alto desempenho diretamente de `src/wasm/`.
- [Virtual DOM (`VNode`)](./vnode.md): representação de nós virtuais com inferência automática de tipo pelo compilador.
- [Tipos e Erros](./types.md): interfaces estruturadas para propriedades de rota, links e erros.

## Integração com Tailwind CSS

Defina `project.target` como `web` e `css.tailwind` como `true` em `tyrus.json`. O Tyrus continua aceitando a antiga chave `tailwind` no nível superior em projetos existentes, mas novas configurações devem usar `css.tailwind`. `tyrus new --target web` pergunta se deve ativar essa opção e prepara o CLI standalone oficial do Tailwind CSS 4.3.5; ativá-la manualmente prepara o CLI antes do próximo `tyrus build` ou `tyrus dev`. O executável fica no cache do usuário e seu SHA-256 é conferido com o checksum da release antes da instalação. Se a preparação falhar, o Tyrus informa o erro e tenta novamente após cinco segundos até concluir ou você interromper o processo com Ctrl+C. Os builds web executam o Tailwind para analisar os arquivos `.tyr` e o `index.html`, depois combinam o resultado com o stylesheet da aplicação. O CSS dos componentes continua escopado pelo Tyrus com seletores `data-tyr`. Durante `tyrus dev`, alterações em `app.js`, inclusive classes Tailwind alteradas em arquivos `.tyr`, recarregam a página automaticamente; alterações somente em `app.css` atualizam o link da folha de estilos sem recarregar a página. Se não houver um link correspondente, o Tyrus recarrega a página. A página verifica alterações uma vez por segundo e pausa enquanto a aba está oculta, verificando de novo assim que a aba volta a ficar visível.

```json
{
  "project": { "target": "web" },
  "css": { "tailwind": true }
}
```

## Variáveis de Ambiente no Navegador

Bundles do navegador são arquivos públicos. Um build web inclui como literais JavaScript somente as variáveis declaradas em `security.envFile` cujos nomes começam com `TYRUS_PUBLIC_`; nunca coloque credenciais, chaves de assinatura ou tokens privados nesse prefixo. O ambiente do build tem precedência sobre o valor do arquivo env, exceto quando `security.envSealed` está habilitado, como no runtime nativo. Os valores são interpretados conforme o `@type` declarado e verificados pelos validadores antes da emissão. Acesse-os com `process.env.TYRUS_PUBLIC_API_URL`. O acesso a uma variável privada ou ao objeto `process.env` inteiro interrompe o build web, para que valores privados não sejam inseridos silenciosamente no código do navegador. Considere todo valor `TYRUS_PUBLIC_*` visível para qualquer pessoa que baixe o bundle.

```env
# @type(string)
TYRUS_PUBLIC_API_URL=https://api.example.com
```

```tyrus
const apiUrl: string = process.env.TYRUS_PUBLIC_API_URL;
```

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

## Propriedade reativa

Um componente funcional é proprietário da subárvore renderizada e a descarta quando o ramo ou a rota é removido. Um effect é proprietário de suas inscrições e das limpezas de cada execução; um valor computed é descartado junto do owner em que foi criado. Um resource aborta a solicitação ativa quando esse owner é descartado. Listeners de DOM e helpers do navegador que documentam suporte a owners registram seu disposer no owner ativo; chame o disposer retornado diretamente quando o trabalho precisar terminar antes. Owners e disposers são idempotentes.

## Inspetor de desenvolvimento

Quando um projeto web é executado por `tyrus dev`, o navegador recebe um inspetor reativo disponível apenas em desenvolvimento. Abra-o com `Alt+Shift+Y` para inspecionar signals, valores computed, effects ativos, resources, owners, IDs de dependências e a linha do tempo recente de eventos. Os filtros abrangem componente, rota, tipo de nó e busca textual. Os registros de signals e effects apontam para arquivo, linha e coluna Tyrus por meio de source maps de desenvolvimento do bundle principal e dos chunks lazy; a localização corresponde ao statement emitido mais próximo. O conteúdo de strings e os valores de objetos são redigidos, a linha do tempo em memória é limitada a 500 eventos e nenhum dado de depuração é enviado para fora do navegador. Selecione **Open separate window** para mover o inspetor a um painel de desenvolvimento em tela cheia e deixar a área da aplicação livre; o painel lê o snapshot da janela da aplicação na mesma origem.

## Metadados do Build

`tyrus build` grava `target/web/module-graph.json` e `dist/module-graph.json`. O manifesto registra módulos Tyrus, imports estáticos resolvidos, imports apenas de tipo, o intervalo de cada módulo no programa achatado, símbolos exportados pelo compilador e chunks de rota com suas folhas de estilo com escopo. Exports de módulos importados usados como valores `component` de rotas são emitidos em chunks JavaScript separados e carregados na primeira renderização; módulos compartilhados e o runtime permanecem em `app.js`. Um estado de carregamento e um botão de nova tentativa tratam o download. `Link` e `NavLink` aceitam `prefetch={true}` para carregar a rota correspondente ao passar o ponteiro ou ao receber foco pelo teclado; isso fica desativado por padrão e compartilha carregamentos em andamento com a navegação. Componentes inline e rotas com `element` permanecem no bundle inicial.

## Publicação

O manifesto versão 3 permanece em `dist/module-graph.json`; `dynamicImports` mapeia a entrada `app.js` para os módulos de rota, e `lazyChunks` registra cada chunk, export e folha de estilos opcional. Os nomes dos chunks JavaScript e CSS incluem impressões digitais do conteúdo, então um host estático pode armazenar esses arquivos como imutáveis; mantenha `app.js`, `app.css` e o manifesto sujeitos à revalidação para que um novo build possa apontar para os nomes atuais dos chunks. As referências geradas à entrada e aos chunks são relativas, então a saída pode ficar sob um subdiretório de URL quando o host preservar a estrutura `app.js` e `chunks/`. O Tyrus não gera service worker nem cache offline e ainda não oferece uma configuração de caminho-base.

## Builds de produção

`tyrus build --release` compila o programa nativo com otimizações de release e grava JavaScript compacto em `dist/app.js` e em cada chunk de rota; quando a aplicação gera CSS, `dist/app.css` também é compactado. O build remove comentários JavaScript e espaços desnecessários, preservando limites de linha, strings, expressões regulares e o conteúdo de template literals. Ele não renomeia identificadores nem faz tree shaking.
