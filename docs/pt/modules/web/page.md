---
title: Página, Histórico e Rolagem
description: Altere o título e os metadados, navegue pelo histórico, leia a URL e acompanhe o tamanho e a rolagem da janela no tyrus:web.
---

# Página, Histórico e Rolagem

Estas funções agem sobre a página como um todo: título e metadados, histórico do navegador, URL, visibilidade da aba e o tamanho e a posição de rolagem da janela.

## Funções

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `setTitle` | `(title: string) => void` | Atualiza o título do documento no navegador (`document.title`). |
| `setMeta` | `(name: string, content: string) => void` | Define ou atualiza uma tag `<meta>` no `<head>` do documento. |
| `setDocumentFavicon` | `(url: string) => void` | Atualiza ou cria o link do icone (favicon) no cabecalho da pagina. |
| `createDynamicFavicon` | `(emojiOrUrl: string) => void` | Atualiza dinamicamente o favicon do documento com URL de imagem ou emoji renderizado em canvas. |
| `historyBack` | `() => void` | Volta um passo no histórico de navegação da sessão. |
| `historyForward` | `() => void` | Avança um passo no histórico de navegação da sessão. |
| `historyGo` | `(delta: i32) => void` | Move passos relativos no histórico da sessão do navegador. |
| `createHistoryState` | `(key: string, value: string) => void` | Atualiza ou armazena par chave-valor diretamente no estado do historico. |
| `reloadPage` | `() => void` | Recarrega a página atual no navegador. |
| `printPage` | `() => void` | Abre a caixa de diálogo de impressão nativa do navegador. |
| `getReferrer` | `() => string` | Retorna a URL do documento de origem que direcionou a pagina atual. |
| `getSearchParam` | `(name: string) => string?` | Le um parametro da query string da URL atual. |
| `setSearchParam` | `(name: string, value: string) => void` | Atualiza um parametro da URL sem recarregar a pagina. |
| `getHash` | `() => string` | Retorna o fragmento hash atual da URL. |
| `setHash` | `(hash: string) => void` | Atualiza o fragmento hash da URL. |
| `matchRoute` | `(pattern: string, path: string) => string?` | Compara um padrão de rota com um caminho e retorna os parâmetros como JSON; escapes percentuais malformados não correspondem à rota. |
| `isDocumentVisible` | `() => boolean` | Retorna verdadeiro se o documento da página estiver visível. |
| `isDocumentFocused` | `() => boolean` | Retorna verdadeiro se o documento possui o foco da janela. |
| `onVisibilityChange` | `(callback: (visible: boolean) => void) => () => void` | Monitora mudancas no estado de visibilidade da pagina com limpeza. |
| `createPageVisibilityTracker` | `(onVisible: () => void, onHidden: () => void) => () => void` | Rastreia visibilidade da pagina acionando callbacks quando a aba fica visivel ou oculta. |
| `createPageLeave` | `(onLeave: () => void) => () => void` | Aciona callback quando o cursor sai pelo limite superior do documento. |
| `createBeforeUnloadPrompt` | `(message: string, isDirty: () => boolean) => () => void` | Intercepta beforeunload da janela solicitando confirmacao se houver alteracoes nao salvas. |
| `isPrerender` | `() => boolean` | Verifica se o documento esta sendo executado em modo de pre-renderizacao. |
| `prefersColorScheme` | `() => string` | Retorna `"dark"` ou `"light"` conforme a preferência de tema do sistema operacional. |
| `prefersReducedMotion` | `() => boolean` | Retorna true se o usuário configurou redução de efeitos visuais de movimento. |
| `createMediaQueryList` | `(query: string, onChange: (matches: boolean) => void) => () => void` | Escuta estado de correspondencia de media query CSS com disparo inicial e descarte de eventos. |
| `windowSize` | `() => [() => i32, () => i32]` | Retorna leitores reativos para innerWidth e innerHeight da janela. |
| `windowScroll` | `() => [() => i32, () => i32]` | Retorna leitores reativos para scrollX e scrollY da janela. |
| `windowWidth` | `() => i32` | Retorna a largura interna da janela do navegador em pixels. |
| `windowHeight` | `() => i32` | Retorna a altura interna da janela do navegador em pixels. |
| `windowScrollX` | `() => i32` | Retorna a coordenada horizontal atual de rolagem da janela. |
| `windowScrollY` | `() => i32` | Retorna a coordenada vertical atual de rolagem da janela. |
| `getVisualViewportHeight` | `() => f64` | Retorna altura exata do visual viewport compensando teclado virtual em dispositivos moveis. |
| `isVirtualKeyboardOpen` | `() => boolean` | Detecta se o teclado virtual movel na tela esta visivel no momento. |
| `scrollTo` | `(x: i32, y: i32) => void` | Rola a janela até coordenadas específicas. |
| `scrollBy` | `(x: i32, y: i32) => void` | Desloca a rolagem da janela pela distância informada. |
| `scrollIntoView` | `(selector: string, smooth?: boolean) => void` | Rola o elemento correspondente para dentro da area visivel. |
| `scrollIntoViewSmooth` | `(selector: string, block?: string) => void` | Rola viewport suavemente para alinhar elemento alvo no topo, centro ou base. |
| `scrollToElement` | `(selector: string, behavior?: string) => void` | Rola a viewport para trazer o elemento correspondente a visao. |
| `scrollToTop` | `() => void` | Rola suavemente a janela ate o topo absoluto (scrollY: 0). |
| `scrollToBottom` | `() => void` | Rola suavemente a janela ate o final do corpo do documento. |
| `createSmoothScrollTop` | `(smooth?: boolean) => void` | Rola janela ou documento principal de forma suave ou instantanea para o topo. |
| `createSmoothScrollBottom` | `(smooth?: boolean) => void` | Rola janela ou documento principal de forma suave ou instantanea para o final. |
| `createScrollToOffset` | `(selector: string, top: i32, left?: i32, smooth?: boolean) => void` | Rola container ou documento para coordenadas de pixel exatas com animacao suave opcional. |
| `lockScroll` | `() => void` | Bloqueia rolagem do corpo do documento compensando a largura da barra de rolagem. |
| `unlockScroll` | `() => void` | Restaura a rolagem do corpo do documento e o espacamento original. |
| `getScrollbarWidth` | `() => f64` | Mede largura da barra de rolagem do sistema em pixels via elemento invisivel. |
| `createScrollProgress` | `(onProgress: (percent: f64) => void, selector?: string) => () => void` | Calcula continuamente o percentual de rolagem para barras e indicadores de leitura. |
| `createScrollSpy` | `(headingsSelector: string, onActive: (activeId: string) => void) => () => void` | Rastreia rolagem da pagina destacando o identificador da secao de navegacao ativa. |
| `createInfiniteScroll` | `(selector: string, onLoadMore: () => void, distance?: i32) => () => void` | Observa a rolagem do conteiner para disparar paginacao automatica de conteudo. |

## Dimensões Reativas da Janela

`windowSize()` e `windowScroll()` retornam pares de getters reativos `i32`. Eles assinam os eventos somente quando chamados dentro de um componente ativo ou de um owner criado por `createRoot`. Todos os chamadores ativos compartilham um único listener de `resize` e um de `scroll`, independentemente da quantidade de getters ou owners; descartar um owner remove somente suas assinaturas, e o listener do navegador é removido após o descarte do último assinante. Chamadas fora de um owner retornam a leitura atual sem instalar listeners globais. Medidas fracionárias do navegador são truncadas para corresponder à API `i32`.

```tyrus
import { windowScroll, windowSize } from "tyrus:web";

const ViewportInfo = () => {
    const [width, height] = windowSize();
    const [scrollX, scrollY] = windowScroll();

    return (
        <p>Viewport: {width()} x {height()}, scroll: {scrollX()}, {scrollY()}</p>
    );
};
```
