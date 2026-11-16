---
title: Tipos de tyrus:web
description: Tipos e representações de erro exportados por tyrus:web.
---

# Tipos de tyrus:web

::: tip Tipos devem ser importados por nome
Como nos outros módulos nativos do Tyrus, uma interface exportada deve ser importada pelo nome quando for escrita em uma anotação de tipo. O tipo de retorno de componentes JSX é inferido, então não é necessário importar `VNode` apenas para anotar um componente.
:::

## Índice de tipos

| Tipo | Descrição |
|------|-------------|
| [`VNode`](#vnode) | Tipo opaco de nó JSX; o tipo de retorno de componentes é inferido. |
| [`Signal`](#signal) | Tipo genérico do valor reativo retornado por `signal`. |
| [`RouteProps`](#routeprops) | Padrão de caminho, visualização renderizada e parâmetros da rota. |
| [`LinkProps`](#linkprops) | Destino e comportamento de clique de `Link`. |
| [`NavLinkProps`](#navlinkprops) | Destino e classe ativa de `NavLink`. |
| [`EventTarget`](#eventtarget) | Valor e estado marcado expostos por eventos web. |
| [`FormEvent`](#formevent) | Alvo e métodos de controle dos eventos de formulário. |
| [`MouseEvent`](#mouseevent) | Coordenadas e métodos de controle dos eventos de mouse. |
| [`KeyboardEvent`](#keyboardevent) | Identificação da tecla e métodos de controle dos eventos de teclado. |
| [`DragEvent`](#dragevent) | Coordenadas do ponteiro durante arraste. |
| [`TouchEvent`](#touchevent) | Quantidade de pontos de toque ativos. |
| [`FocusEvent`](#focusevent) | Indica se o alvo está com foco. |
| [`ShowProps`](#showprops) | Condição e conteúdo alternativo de `<Show>`. |
| [`For`](#for) | Itens e conteúdo alternativo de `<For>`. |
| [`SwitchProps`](#switchprops) | Conteúdo alternativo de `<Switch>`. |
| [`MatchProps`](#matchprops) | Condição de um ramo `<Match>`. |
| [`ErrorBoundaryProps`](#errorboundaryprops) | Interface alternativa ou callback de recuperação de `<ErrorBoundary>`. |
| [`WebError`](#weberror) | Código estável e mensagem legível de falhas do runtime web. |
| [`SuspenseProps`](#suspenseprops) | Conteúdo alternativo para recursos assíncronos pendentes. |
| [`Resource`](#resource) | Dados reativos assíncronos com estado de carregamento e erro. |
| [`PortalProps`](#portalprops) | Elemento ou seletor de destino para `<Portal>`. |
| [`DynamicProps`](#dynamicprops) | Componente ou tag selecionado por `<Dynamic>`. |
| [`GeoPosition`](#geoposition) | Latitude, longitude e precisão da geolocalização. |
| [`BatteryInfo`](#batteryinfo) | Carga da bateria e informações sobre o tempo de carregamento. |
| [`ScreenInfo`](#screeninfo) | Dimensões da tela e profundidade de cor. |
| [`NetworkInfo`](#networkinfo) | Tipo efetivo de conexão, largura de banda, latência e economia de dados. |
| [`StorageEstimate`](#storageestimate) | Cota de armazenamento da origem e uso atual. |
| [`DomRect`](#domrect) | Limites do elemento em relação à área visível. |
| [`VirtualForProps`](#virtualforprops) | Janela de altura fixa, chave estável e opções do contêiner de `<VirtualFor>`. |
| [`VirtualWindow`](#virtualwindow) | Intervalo de itens visíveis e deslocamentos de layout da virtualização. |

## VNode

`VNode` representa um elemento, fragmento ou retorno de componente de virtual DOM. Consulte a documentação dedicada de [`VNode`](./vnode.md) para detalhes sobre seu ciclo de vida.



<!-- @include: ../../../.fragments/modules/web/types/vnode.md -->
## Signal

`Signal<T>` é o tipo do getter reativo retornado por `signal`. Chamá-lo lê o valor atual e inscreve a computação reativa ativa.



<!-- @include: ../../../.fragments/modules/web/types/signal.md -->
## RouteProps

Propriedades passadas para [`Route`](./route.md) e recebidas pelos componentes de página:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `path` | `string` | O padrão de URL a ser correspondido. |
| `component` | `unknown?` | Função componente opcional a ser renderizada. |
| `element` | `unknown?` | Elemento JSX opcional a ser renderizado. |
| `params` | `unknown?` | Parâmetros dinâmicos extraídos da URL. |



<!-- @include: ../../../.fragments/modules/web/types/routeprops.md -->
## LinkProps

Propriedades aceitas por [`Link`](./link.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `to` | `string` | Caminho de destino da rota. |
| `class` | `string?` | Nome opcional de classe CSS. |
| `className` | `string?` | Alias de `class`. |
| `target` | `string?` | Destino nativo da âncora. |
| `rel` | `string?` | Atributo nativo de relação. |
| `download` | `(string | bool)?` | Atributo nativo de download. |
| `id` | `string?` | Identificador nativo da âncora. |
| `title` | `string?` | Título nativo da âncora. |
| `aria-label` | `string?` | Nome acessível da âncora. |
| `onClick` | `unknown?` | Manipulador opcional de evento de clique. |



<!-- @include: ../../../.fragments/modules/web/types/linkprops.md -->
## NavLinkProps

Propriedades aceitas por [`NavLink`](./link.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `to` | `string` | Caminho de destino da rota. |
| `class` | `string?` | Nome de classe CSS base. |
| `className` | `string?` | Alias de `class`. |
| `activeClass` | `string?` | Classe CSS aplicada quando ativo (padrão: `"active"`). |
| `exact` | `bool?` | Exige correspondência exata da rota. |
| `target` | `string?` | Destino nativo da âncora. |
| `rel` | `string?` | Atributo nativo de relação. |
| `download` | `(string | bool)?` | Atributo nativo de download. |
| `id` | `string?` | Identificador nativo da âncora. |
| `title` | `string?` | Título nativo da âncora. |
| `aria-label` | `string?` | Nome acessível da âncora. |
| `aria-current` | `string?` | Valor do estado ativo; padrão: `"page"`. |
| `onClick` | `unknown?` | Manipulador opcional de evento de clique. |



<!-- @include: ../../../.fragments/modules/web/types/navlinkprops.md -->
## EventTarget

Objeto de destino que entrega dados de entrada em eventos de formulário:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `value` | `string` | Valor de texto ou numérico atual inserido no elemento alvo. |
| `checked` | `boolean?` | Estado de seleção para checkboxes e radio buttons. |
| `name` | `string?` | Atributo de nome do controle de formulário. |



<!-- @include: ../../../.fragments/modules/web/types/eventtarget.md -->
## FormEvent

Evento sintético de formulário repassado aos manipuladores `onInput`, `onChange` e outros eventos de DOM:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `target` | `EventTarget` | O elemento do DOM que recebeu a interação do usuário. |
| `preventDefault` | `(() => void)?` | Cancela o comportamento padrão do navegador quando invocado. |
| `stopPropagation` | `(() => void)?` | Impede a propagação do evento na árvore DOM. |



<!-- @include: ../../../.fragments/modules/web/types/formevent.md -->
## MouseEvent

Evento de mouse sintético repassado aos manipuladores `onClick`, `onMouseDown` e outros manipuladores de clique:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `target` | `EventTarget` | O elemento do DOM que recebeu o evento de mouse. |
| `clientX` | `i32` | Coordenada horizontal dentro da viewport do cliente. |
| `clientY` | `i32` | Coordenada vertical dentro da viewport do cliente. |
| `preventDefault` | `(() => void)?` | Cancela o comportamento padrão do navegador quando invocado. |
| `stopPropagation` | `(() => void)?` | Impede a propagação do evento na árvore DOM. |



<!-- @include: ../../../.fragments/modules/web/types/mouseevent.md -->
## KeyboardEvent

Evento de teclado sintético repassado aos manipuladores `onKeyDown`, `onKeyUp` e `onKeyPress`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `target` | `EventTarget` | O elemento do DOM em foco durante a digitação. |
| `key` | `string` | Valor textual da tecla pressionada (ex: `"Enter"`, `"Escape"`). |
| `code` | `string` | Código físico do identificador da tecla. |
| `preventDefault` | `(() => void)?` | Cancela o comportamento padrão do navegador quando invocado. |
| `stopPropagation` | `(() => void)?` | Impede a propagação do evento na árvore DOM. |




<!-- @include: ../../../.fragments/modules/web/types/keyboardevent.md -->
## DragEvent

Dados simplificados de arraste expostos pelos handlers de eventos web do Tyrus:

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `clientX` | `i32` | Coordenada horizontal do ponteiro na área visível. |
| `clientY` | `i32` | Coordenada vertical do ponteiro na área visível. |



<!-- @include: ../../../.fragments/modules/web/types/dragevent.md -->
## TouchEvent

Dados simplificados de toque expostos pelos handlers de eventos web do Tyrus:

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `touchesCount` | `i32` | Quantidade de pontos de toque ativos. |



<!-- @include: ../../../.fragments/modules/web/types/touchevent.md -->
## FocusEvent

Dados simplificados de foco expostos pelos handlers de eventos web do Tyrus:

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `isFocused` | `boolean` | Indica se o alvo está com foco. |



<!-- @include: ../../../.fragments/modules/web/types/focusevent.md -->
## ShowProps

Propriedades aceitas pelo componente de renderização condicional `<Show>`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `when` | `boolean` | Condição booleana que controla se os nós filhos são exibidos. |
| `fallback` | `unknown?` | Nó ou componente opcional exibido quando `when` resulta em falso. |



<!-- @include: ../../../.fragments/modules/web/types/show.md -->
## For

Propriedades aceitas pelo componente de renderização de listas reativas `<For>`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `each` | `unknown` | Um array ou acessor reativo que retorna uma coleção de itens para iteração. |
| `fallback` | `unknown?` | Nó ou componente opcional exibido quando a coleção estiver vazia. |
| `keyBy` | `string?` | Propriedade própria do item que contém uma chave única de texto ou numérica finita. |

Quando `keyBy` é omitido, `<For>` usa a posição do item como chave. Informe `keyBy` para listas de objetos que podem ser reordenadas ou filtradas. As chaves devem ser únicas e estar presentes em todos os itens; chaves inválidas ou duplicadas são reportadas no console e a lista renderizada anterior permanece. Slots de itens reutilizados se movem com suas chaves. Quando a raiz de uma linha keyed é o mesmo componente de função e sua lista de filhos não muda, reordenar ou substituir o item atualiza as propriedades, incluindo `index`, preservando o owner, os signals locais e os nós DOM. Outros formatos de raiz são renderizados novamente e o escopo anterior é descartado; a reconciliação recursiva de VNodes para todos os formatos ainda está pendente.



<!-- @include: ../../../.fragments/modules/web/types/for.md -->
## SwitchProps

Propriedades aceitas pelo componente de fluxo condicional exclusivo `<Switch>`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `fallback` | `unknown?` | Nó ou componente opcional exibido quando nenhuma ramificação `<Match>` corresponder. |



<!-- @include: ../../../.fragments/modules/web/types/switch.md -->
## MatchProps

Propriedades aceitas pelo ramo condicional `<Match>` dentro de `<Switch>`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `when` | `boolean` | Condição booleana que controla se este ramo é renderizado. |



<!-- @include: ../../../.fragments/modules/web/types/match.md -->
## ErrorBoundaryProps

Propriedades aceitas pelo componente de contenção de erros de runtime [`<ErrorBoundary>`](./error-boundary.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `fallback` | `unknown?` | Nó ou callback de contingência opcional `(err: WebError, reset: () => void) => VNode` renderizado quando uma subárvore falha. |



<!-- @include: ../../../.fragments/modules/web/types/errorboundary.md -->
## WebError

`WebError` representa uma falha do runtime do navegador, incluindo montagem no DOM, despacho de sinais e falhas HTTP retornadas por `fetchJson`, `postJson`, `putJson`, `patchJson`, `deleteJson` ou `fetchText`.

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `code` | `string` | Identificador estável do erro (ex: `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Descrição legível da falha. |

Os helpers de busca JSON retornam esses erros dentro de `Result`, não como rejeições de Promise. Os códigos estáveis de requisição incluem `ERR_WEB_FETCH_REQUEST`, `ERR_WEB_FETCH_HTTP`, `ERR_WEB_FETCH_ABORTED`, `ERR_WEB_FETCH_JSON`, `ERR_WEB_POST_REQUEST`, `ERR_WEB_POST_HTTP`, `ERR_WEB_POST_ABORTED`, `ERR_WEB_POST_SERIALIZE` e `ERR_WEB_POST_JSON`.



<!-- @include: ../../../.fragments/modules/web/types/weberror.md -->
## SuspenseProps

Propriedades aceitas pelo componente de coordenação assíncrona [`<Suspense>`](./suspense.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `fallback` | `unknown?` | Nó ou componente de contingência opcional renderizado enquanto recursos filhos estiverem pendentes. |



<!-- @include: ../../../.fragments/modules/web/types/suspense.md -->
## Resource

`Resource<T>` representa um recurso reativo assíncrono gerenciado por `resource()`. Seu acessor chamável expõe as propriedades reativas `loading`, `error` e `status`; `status` pode ser `"pending"`, `"success"` ou `"error"`, conforme a Promise seja concluída. Uma `Promise<Result<T, E>>` cumprida tem status `"success"` mesmo quando seu valor é `Err`; inspecione esse `Result` separadamente. Durante um novo carregamento, os dados anteriores continuam legíveis enquanto o status é `"pending"`; após uma rejeição, eles permanecem disponíveis com status `"error"` e o erro mais recente. Seu fetcher recebe um valor opaco `unknown` que pode ser passado como sinal de cancelamento. `refetch` aborta a requisição anterior quando possível. Chamar `mutate(value)` aborta a requisição ativa, armazena `value`, limpa o erro, define `loading` como `false` e `status` como `"success"`; resultados da requisição cancelada são ignorados. Depois que o escopo proprietário é descartado, `mutate` não faz nada.

| Membro | Tipo | Descrição |
|--------|------|-----------|
| `()` | `() => T` | Lê reativamente o valor mais recente do recurso. |
| `loading` | `boolean` | Indica se a requisição atual está pendente. |
| `error` | `unknown?` | O erro da requisição rejeitada mais recente, se houver. |
| `status` | `string` | `"pending"`, `"success"` ou `"error"` para a requisição atual. |
| `refetch` | `() => void` | Inicia uma nova requisição e aborta a anterior quando possível. |
| `mutate` | `(value: T) => void` | Confirma um valor local como dado bem-sucedido e cancela a requisição ativa quando possível. |

Requisições simultâneas seguem a semântica de prevalência da solicitação mais recente, e resultados concluídos após o descarte do escopo reativo proprietário são ignorados. O descarte do owner envia um sinal de cancelamento quando `AbortController` está disponível; um fetcher ou uma operação de rede que ignore o sinal pode continuar, mas seu resultado não pode atualizar o recurso descartado.



<!-- @include: ../../../.fragments/modules/web/types/resource.md -->
## PortalProps

Propriedades aceitas pelo componente de sobreposição [`<Portal>`](./portal.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `mount` | `unknown?` | Elemento DOM de destino ou seletor CSS onde os filhos serão montados (padrão: `document.body`). |



<!-- @include: ../../../.fragments/modules/web/types/portal.md -->
## DynamicProps

Propriedades aceitas pelo componente de renderização dinâmica [`<Dynamic>`](./dynamic.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `component` | `unknown` | Função de componente, nome de tag em string ou sinal reativo que determina o elemento a ser renderizado. |



<!-- @include: ../../../.fragments/modules/web/types/dynamic.md -->
## GeoPosition

Representa as coordenadas de posição geográfica e precisão do dispositivo cliente retornadas por `getCurrentPosition`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `latitude` | `f64` | Coordenada de latitude em graus decimais. |
| `longitude` | `f64` | Coordenada de longitude em graus decimais. |
| `accuracy` | `f64` | Nível de precisão das coordenadas medido em metros. |



<!-- @include: ../../../.fragments/modules/web/types/geoposition.md -->
## BatteryInfo

Representa a telemetria da bateria do dispositivo e o status de carregamento retornados por `getBattery`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `level` | `f64` | Nível atual da bateria entre `0.0` (vazia) e `1.0` (cheia). |
| `charging` | `boolean` | True se a bateria do dispositivo estiver carregando no momento. |
| `chargingTime` | `f64` | Tempo estimado restante até carga completa em segundos. |



<!-- @include: ../../../.fragments/modules/web/types/batteryinfo.md -->
## ScreenInfo

Representa dimensões físicas e propriedades da tela do monitor retornadas por `getScreenInfo`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `width` | `i32` | Largura total da tela em pixels. |
| `height` | `i32` | Altura total da tela em pixels. |
| `availWidth` | `i32` | Largura disponível da tela excluindo barras do sistema. |
| `availHeight` | `i32` | Altura disponível da tela excluindo barras do sistema. |
| `colorDepth` | `i32` | Profundidade de cor em bits da tela. |



<!-- @include: ../../../.fragments/modules/web/types/screeninfo.md -->
## NetworkInfo

Representa telemetria de conectividade e rede retornada por `getNetworkInfo`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `effectiveType` | `string` | Tipo efetivo da conexão (ex: `"4g"`, `"3g"`). |
| `downlink` | `f64` | Largura de banda estimada para download em megabits por segundo. |
| `rtt` | `i32` | Latência estimada de ida e volta em milissegundos. |
| `saveData` | `boolean` | Verdadeiro se o usuário ativou o modo de economia de dados. |



<!-- @include: ../../../.fragments/modules/web/types/networkinfo.md -->
## StorageEstimate

Representa métricas de cota e utilização de armazenamento local retornadas por `getStorageEstimate`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `quota` | `f64` | Cota total de armazenamento alocada para esta origem em bytes. |
| `usage` | `f64` | Quantidade de espaço consumida por bancos e caches locais em bytes. |



<!-- @include: ../../../.fragments/modules/web/types/storageestimate.md -->
## DomRect

Representa coordenadas e dimensões retangulares de um elemento retornadas por `getElementRect`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `x` | `f64` | Posição horizontal da origem do elemento em relação à viewport. |
| `y` | `f64` | Posição vertical da origem do elemento em relação à viewport. |
| `width` | `f64` | Largura total do elemento em pixels. |
| `height` | `f64` | Altura total do elemento em pixels. |
| `top` | `f64` | Borda superior em relação à viewport. |
| `right` | `f64` | Borda direita em relação à viewport. |
| `bottom` | `f64` | Borda inferior em relação à viewport. |
| `left` | `f64` | Borda esquerda em relação à viewport. |



<!-- @include: ../../../.fragments/modules/web/types/domrect.md -->
## VirtualForProps

Propriedades aceitas pelo componente de virtualização de listas com altura fixa `<VirtualFor>`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `each` | `unknown` | Um array ou accessor reativo que retorna a coleção. |
| `itemHeight` | `i32` | Altura fixa e positiva da linha em pixels. |
| `height` | `i32` | Altura positiva da área de rolagem em pixels. |
| `keyBy` | `string` | Propriedade própria do item com chave única em string ou número finito. |
| `overscan` | `i32?` | Inteiro de 0 a 1000; linhas adicionais renderizadas antes e depois da área visível, padrão 3. |
| `fallback` | `unknown?` | Conteúdo opcional para coleção vazia. |
| `className` | `string?` | Classe aplicada ao contêiner de rolagem. |
| `aria-label` | `string?` | Rótulo acessível aplicado ao contêiner de rolagem. |

O callback de renderização recebe `(item, originalIndex)`. As linhas devem manter a altura declarada; este componente não mede linhas de altura variável.



<!-- @include: ../../.fragments/modules/web/types/virtualforprops.md -->

## VirtualWindow

Representa métricas de fatia de virtualização calculadas retornadas por `calculateVirtualWindow`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `startIndex` | `i32` | Índice base zero do primeiro item a ser renderizado na janela virtual. |
| `endIndex` | `i32` | Índice limite superior exclusivo de itens a renderizar na janela virtual. |
| `offsetY` | `i32` | Deslocamento vertical superior em pixels para posicionamento do espaçador. |
| `totalHeight` | `i32` | Altura total calculada em pixels combinando todos os itens. |



<!-- @include: ../../../.fragments/modules/web/types/virtualwindow.md -->
