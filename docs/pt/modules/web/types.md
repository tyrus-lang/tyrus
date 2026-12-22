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
| [`VNode`](./types/vnode.md) | Tipo opaco de nó JSX; o tipo de retorno de componentes é inferido. |
| [`Signal`](./types/signal.md) | Tipo genérico do valor reativo retornado por `signal`. |
| [`RouteProps`](./types/routeprops.md) | Padrão de caminho, visualização renderizada e parâmetros da rota. |
| [`LocationInfo`](./types/locationinfo.md) | Caminho, query e fragmento atuais retornados por `location`. |
| [`LinkProps`](./types/linkprops.md) | Destino e comportamento de clique de `Link`. |
| [`NavLinkProps`](./types/navlinkprops.md) | Destino e classe ativa de `NavLink`. |
| [`EventTarget`](./types/eventtarget.md) | Um elemento da página, como os eventos e `queryElement` o entregam. |
| [`FormEvent`](./types/formevent.md) | Alvo e métodos de controle dos eventos de formulário. |
| [`MouseEvent`](./types/mouseevent.md) | Coordenadas e métodos de controle dos eventos de mouse. |
| [`PointerEvent`](./types/pointerevent.md) | Um evento de mouse que também diz de qual ponteiro veio. |
| [`KeyboardEvent`](./types/keyboardevent.md) | Identificação da tecla e métodos de controle dos eventos de teclado. |
| [`DragEvent`](./types/dragevent.md) | Coordenadas do ponteiro, dados transferidos e métodos de controle do arraste. |
| [`DataTransfer`](./types/datatransfer.md) | Dados transportados por uma operação de arraste. |
| [`WebFile`](./types/webfile.md) | Um arquivo que o visitante escolheu ou soltou na página. |
| [`WebDate`](./types/webdate.md) | Um momento no fuso horário do visitante. |
| [`TouchEvent`](./types/touchevent.md) | Quantidade de pontos de toque ativos. |
| [`FocusEvent`](./types/focusevent.md) | Se o alvo tem foco, e de onde o foco veio ou para onde foi. |
| [`ShowProps`](./types/showprops.md) | Condição e conteúdo alternativo de `<Show>`. |
| [`ForProps`](./types/forprops.md) | Itens e conteúdo alternativo de `<For>`. |
| [`SwitchProps`](./types/switchprops.md) | Conteúdo alternativo de `<Switch>`. |
| [`MatchProps`](./types/matchprops.md) | Condição de um ramo `<Match>`. |
| [`ErrorBoundaryProps`](./types/errorboundaryprops.md) | Interface alternativa ou callback de recuperação de `<ErrorBoundary>`. |
| [`WebError`](./types/weberror.md) | Código estável e mensagem legível de falhas do runtime web. |
| [`SafeHtml`](./types/safehtml.md) | Valor opaco produzido por `sanitizeHtml` ou `escapeHtmlToSafeHtml` para a fronteira de `unsafeRawHtml`. |
| [`SuspenseProps`](./types/suspenseprops.md) | Conteúdo alternativo para recursos assíncronos pendentes. |
| [`Resource`](./types/resource.md) | Dados reativos assíncronos com estado de carregamento e erro. |
| [`TaskHandle`](./types/taskhandle.md) | Estado reativo e controles de uma tarefa assíncrona. |
| [`PortalProps`](./types/portalprops.md) | Elemento ou seletor de destino para `<Portal>`. |
| [`DynamicProps`](./types/dynamicprops.md) | Componente ou tag selecionado por `<Dynamic>`. |
| [`GeoPosition`](./types/geoposition.md) | Latitude, longitude e precisão da geolocalização. |
| [`BatteryInfo`](./types/batteryinfo.md) | Carga da bateria e informações sobre o tempo de carregamento. |
| [`ScreenInfo`](./types/screeninfo.md) | Dimensões da tela e profundidade de cor. |
| [`NetworkInfo`](./types/networkinfo.md) | Tipo efetivo de conexão, largura de banda, latência e economia de dados. |
| [`StorageEstimate`](./types/storageestimate.md) | Cota de armazenamento da origem e uso atual. |
| [`DomRect`](./types/domrect.md) | Limites do elemento em relação à área visível. |
| [`VirtualForProps`](./types/virtualforprops.md) | Janela de altura fixa, chave estável e opções do contêiner de `<VirtualFor>`. |
| [`VirtualWindow`](./types/virtualwindow.md) | Intervalo de itens visíveis e deslocamentos de layout da virtualização. |

