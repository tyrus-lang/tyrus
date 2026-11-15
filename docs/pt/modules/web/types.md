---
title: Tipos de tyrus:web
description: Tipos e representações de erro exportados por tyrus:web.
---

# Tipos de tyrus:web

::: tip Tipos devem ser importados por nome
Como em todos os módulos nativos do Tyrus, interfaces exportadas por `tyrus:web` devem ser importadas explicitamente por nome ao serem referenciadas em anotações de tipo.
:::

## VNode

`VNode` representa um elemento, fragmento ou retorno de componente de virtual DOM. Consulte a documentação dedicada de [`VNode`](./vnode.md) para detalhes sobre seu ciclo de vida.

## RouteProps

Propriedades passadas para [`Route`](./route.md) e recebidas pelos componentes de página:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `path` | `string` | O padrão de URL a ser correspondido. |
| `component` | `unknown?` | Função componente opcional a ser renderizada. |
| `element` | `unknown?` | Elemento JSX opcional a ser renderizado. |
| `params` | `unknown?` | Parâmetros dinâmicos extraídos da URL. |

## LinkProps

Propriedades aceitas por [`Link`](./link.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `to` | `string` | Caminho de destino da rota. |
| `class` | `string?` | Nome opcional de classe CSS. |
| `onClick` | `unknown?` | Manipulador opcional de evento de clique. |

## NavLinkProps

Propriedades aceitas por [`NavLink`](./link.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `to` | `string` | Caminho de destino da rota. |
| `class` | `string?` | Nome de classe CSS base. |
| `activeClass` | `string?` | Classe CSS aplicada quando ativo (padrão: `"active"`). |
| `onClick` | `unknown?` | Manipulador opcional de evento de clique. |

## EventTarget

Objeto de destino que entrega dados de entrada em eventos de formulário:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `value` | `string` | Valor de texto ou numérico atual inserido no elemento alvo. |
| `checked` | `boolean?` | Estado de seleção para checkboxes e radio buttons. |
| `name` | `string?` | Atributo de nome do controle de formulário. |

## FormEvent

Evento sintético de formulário repassado aos manipuladores `onInput`, `onChange` e outros eventos de DOM:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `target` | `EventTarget` | O elemento do DOM que recebeu a interação do usuário. |
| `preventDefault` | `(() => void)?` | Cancela o comportamento padrão do navegador quando invocado. |
| `stopPropagation` | `(() => void)?` | Impede a propagação do evento na árvore DOM. |

## MouseEvent

Evento de mouse sintético repassado aos manipuladores `onClick`, `onMouseDown` e outros manipuladores de clique:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `target` | `EventTarget` | O elemento do DOM que recebeu o evento de mouse. |
| `clientX` | `i32` | Coordenada horizontal dentro da viewport do cliente. |
| `clientY` | `i32` | Coordenada vertical dentro da viewport do cliente. |
| `preventDefault` | `(() => void)?` | Cancela o comportamento padrão do navegador quando invocado. |
| `stopPropagation` | `(() => void)?` | Impede a propagação do evento na árvore DOM. |

## KeyboardEvent

Evento de teclado sintético repassado aos manipuladores `onKeyDown`, `onKeyUp` e `onKeyPress`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `target` | `EventTarget` | O elemento do DOM em foco durante a digitação. |
| `key` | `string` | Valor textual da tecla pressionada (ex: `"Enter"`, `"Escape"`). |
| `code` | `string` | Código físico do identificador da tecla. |
| `preventDefault` | `(() => void)?` | Cancela o comportamento padrão do navegador quando invocado. |
| `stopPropagation` | `(() => void)?` | Impede a propagação do evento na árvore DOM. |

## ShowProps

Propriedades aceitas pelo componente de renderização condicional `<Show>`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `when` | `boolean` | Condição booleana que controla se os nós filhos são exibidos. |
| `fallback` | `unknown?` | Nó ou componente opcional exibido quando `when` resulta em falso. |

## ForProps

Propriedades aceitas pelo componente de renderização de listas reativas `<For>`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `each` | `unknown` | Um array ou acessor reativo que retorna uma coleção de itens para iteração. |
| `fallback` | `unknown?` | Nó ou componente opcional exibido quando a coleção estiver vazia. |

## SwitchProps

Propriedades aceitas pelo componente de fluxo condicional exclusivo `<Switch>`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `fallback` | `unknown?` | Nó ou componente opcional exibido quando nenhuma ramificação `<Match>` corresponder. |

## MatchProps

Propriedades aceitas pelo ramo condicional `<Match>` dentro de `<Switch>`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `when` | `boolean` | Condição booleana que controla se este ramo é renderizado. |

## ErrorBoundaryProps

Propriedades aceitas pelo componente de contenção de erros de runtime [`<ErrorBoundary>`](./error-boundary.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `fallback` | `unknown?` | Nó ou callback de contingência opcional `(err: WebError, reset: () => void) => VNode` renderizado quando uma subárvore falha. |

## WebError

`WebError` representa um erro em tempo de execução ocorrido durante montagem no DOM, despacho de sinais ou execução da aplicação web.

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `code` | `string` | Identificador estável do erro (ex: `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Descrição legível da falha. |

## SuspenseProps

Propriedades aceitas pelo componente de coordenação assíncrona [`<Suspense>`](./suspense.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `fallback` | `unknown?` | Nó ou componente de contingência opcional renderizado enquanto recursos filhos estiverem pendentes. |

## Resource

`Resource<T>` representa um recurso reativo assíncrono gerenciado por `resource()`. Fornece um acessor reativo aos dados juntamente com sinais de carregamento e erro.

## PortalProps

Propriedades aceitas pelo componente de sobreposição [`<Portal>`](./portal.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `mount` | `unknown?` | Elemento DOM de destino ou seletor CSS onde os filhos serão montados (padrão: `document.body`). |

## DynamicProps

Propriedades aceitas pelo componente de renderização dinâmica [`<Dynamic>`](./dynamic.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `component` | `unknown` | Função de componente, nome de tag em string ou sinal reativo que determina o elemento a ser renderizado. |

## GeoPosition

Representa as coordenadas de posição geográfica e precisão do dispositivo cliente retornadas por `getCurrentPosition`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `latitude` | `f64` | Coordenada de latitude em graus decimais. |
| `longitude` | `f64` | Coordenada de longitude em graus decimais. |
| `accuracy` | `f64` | Nível de precisão das coordenadas medido em metros. |

## BatteryInfo

Representa a telemetria da bateria do dispositivo e o status de carregamento retornados por `getBattery`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `level` | `f64` | Nível atual da bateria entre `0.0` (vazia) e `1.0` (cheia). |
| `charging` | `boolean` | True se a bateria do dispositivo estiver carregando no momento. |
| `chargingTime` | `f64` | Tempo estimado restante até carga completa em segundos. |

## ScreenInfo

Representa dimensões físicas e propriedades da tela do monitor retornadas por `getScreenInfo`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `width` | `i32` | Largura total da tela em pixels. |
| `height` | `i32` | Altura total da tela em pixels. |
| `availWidth` | `i32` | Largura disponível da tela excluindo barras do sistema. |
| `availHeight` | `i32` | Altura disponível da tela excluindo barras do sistema. |
| `colorDepth` | `i32` | Profundidade de cor em bits da tela. |

## NetworkInfo

Representa telemetria de conectividade e rede retornada por `getNetworkInfo`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `effectiveType` | `string` | Tipo efetivo da conexão (ex: `"4g"`, `"3g"`). |
| `downlink` | `f64` | Largura de banda estimada para download em megabits por segundo. |
| `rtt` | `i32` | Latência estimada de ida e volta em milissegundos. |
| `saveData` | `boolean` | Verdadeiro se o usuário ativou o modo de economia de dados. |

## StorageEstimate

Representa métricas de cota e utilização de armazenamento local retornadas por `getStorageEstimate`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `quota` | `f64` | Cota total de armazenamento alocada para esta origem em bytes. |
| `usage` | `f64` | Quantidade de espaço consumida por bancos e caches locais em bytes. |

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

## VirtualWindow

Representa métricas de fatia de virtualização calculadas retornadas por `calculateVirtualWindow`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `startIndex` | `i32` | Índice base zero do primeiro item a ser renderizado na janela virtual. |
| `endIndex` | `i32` | Índice limite superior exclusivo de itens a renderizar na janela virtual. |
| `offsetY` | `i32` | Deslocamento vertical superior em pixels para posicionamento do espaçador. |
| `totalHeight` | `i32` | Altura total calculada em pixels combinando todos os itens. |

