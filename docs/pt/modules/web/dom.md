---
title: DOM e Elementos
description: Consulte elementos, altere classes, atributos e estilos, observe tamanho e visibilidade e abra diálogos no tyrus:web.
---

# DOM e Elementos

Estas funções agem sobre elementos encontrados por um seletor CSS. Componentes normalmente renderizam a página por JSX; use estes auxiliares para o que o JSX não expressa, como medir ou observar um elemento.

## Funções

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `queryElement` | `(selector: string) => EventTarget?` | Encontra o primeiro elemento que corresponde, para medi-lo, rolá-lo ou usá-lo como imagem de arraste. Ausente quando nada corresponde. |
| `addClass` | `(selector: string, className: string) => void` | Adiciona uma classe CSS ao elemento correspondente ao seletor. |
| `removeClass` | `(selector: string, className: string) => void` | Remove uma classe CSS do elemento correspondente ao seletor. |
| `toggleClass` | `(selector: string, className: string) => boolean` | Alterna uma classe CSS no elemento correspondente ao seletor e retorna sua presenca. |
| `hasClass` | `(selector: string, className: string) => boolean` | Verifica se o elemento correspondente ao seletor contem uma determinada classe. |
| `createCssClassToggle` | `(selector: string, className: string, when: boolean) => void` | Alterna condicionalmente classe CSS no elemento DOM correspondente baseado em booleano. |
| `getElementText` | `(selector: string) => string` | Retorna o textContent do primeiro elemento correspondente ao seletor. |
| `setElementText` | `(selector: string, text: string) => void` | Atualiza o textContent do primeiro elemento correspondente ao seletor. |
| `getElementValue` | `(selector: string) => string` | Le o valor atual de input ou textarea do elemento correspondente ao seletor. |
| `setElementValue` | `(selector: string, value: string) => void` | Atualiza o valor atual de input ou textarea do elemento correspondente ao seletor. |
| `getElementAttribute` | `(selector: string, name: string) => string?` | Le o valor do atributo de um elemento correspondente ao seletor. |
| `setElementAttribute` | `(selector: string, name: string, value: string) => void` | Define o valor do atributo de um elemento correspondente ao seletor. |
| `removeElementAttribute` | `(selector: string, name: string) => void` | Remove o atributo de um elemento correspondente ao seletor. |
| `hasElementAttribute` | `(selector: string, name: string) => boolean` | Verifica se um elemento correspondente ao seletor possui o atributo especificado. |
| `setElementStyle` | `(selector: string, property: string, value: string) => void` | Modifica diretamente propriedade de estilo CSS inline no elemento correspondente. |
| `setElementStyles` | `(selector: string, stylesJson: string) => void` | Aplica multiplos estilos CSS de uma vez no elemento via dicionario JSON. |
| `getElementStyle` | `(selector: string, property: string) => string` | Obtem valor computado de propriedade de estilo CSS do elemento correspondente. |
| `setCssVariable` | `(name: string, value: string) => void` | Define o valor de uma variável CSS customizada no elemento raiz do documento. |
| `getCssVariable` | `(name: string) => string` | Lê o valor computado de uma variável CSS customizada. |
| `setDocumentCssVariable` | `(name: string, value: string, selector?: string) => void` | Define valor de variavel CSS customizada dinamicamente no elemento raiz ou seletor indicado. |
| `supportsCss` | `(property: string, value: string) => boolean` | Valida se o motor CSS suporta o par de propriedade e valor. |
| `supportsCssSelector` | `(selector: string) => boolean` | Valida se o motor CSS do navegador suporta nativamente o seletor informado. |
| `insertHtml` | `(selector: string, position: string, html: string) => void` | Insere marcacao HTML adjacente ao elemento correspondente ao seletor. |
| `removeElement` | `(selector: string) => void` | Remove o elemento correspondente ao seletor da arvore DOM. |
| `getElementRect` | `(selector: string) => DomRect` | Obtem coordenadas geometricas e dimensoes do elemento via getBoundingClientRect. |
| `measureElement` | `(selector: string) => string` | Retorna dimensoes do retangulo delimitador do elemento como JSON. |
| `measureText` | `(text: string, font: string) => f64` | Mede a largura do texto em pixels via contexto de renderizacao canvas. |
| `getElementScroll` | `(selector: string) => string` | Retorna posicoes de rolagem do conteiner como JSON com coordenadas x e y. |
| `setElementScroll` | `(selector: string, x: i32, y: i32, behavior?: string) => void` | Rola um elemento conteiner especifico ate as coordenadas informadas. |
| `focus` | `(selector: string) => void` | Aplica foco ao primeiro elemento correspondente ao seletor CSS. |
| `blur` | `(selector: string) => void` | Remove foco do primeiro elemento correspondente ao seletor CSS. |
| `getSelectionText` | `() => string` | Retorna o texto atualmente selecionado pelo usuario no documento. |
| `clearSelection` | `() => void` | Remove a selecao de texto ativa na janela do navegador. |
| `createIntersectionObserver` | `(selector: string, callback: (isIntersecting: boolean) => void) => () => void` | Monitora a visibilidade de um elemento no viewport. |
| `createIntersectionObserverRatio` | `(selector: string, onRatio: (ratio: f64) => void) => () => void` | Observa mudancas na taxa de intersecao do elemento chamando callback com visibilidade normalizada. |
| `createResizeObserver` | `(selector: string, callback: (width: i32, height: i32) => void) => () => void` | Monitora alterações dimensionais de um elemento na tela. |
| `createMutationObserver` | `(selector: string, callback: () => void) => () => void` | Observa mutacoes na arvore DOM no seletor e retorna funcao de limpeza. |
| `createDomMutationWatcher` | `(selector: string, onMutation: (mutatedCount: i32) => void) => () => void` | Observa mutacoes de filhos e atributos no DOM do elemento notificando contagem de mutacoes. |
| `observeElementSize` | `(selector: string, onResize: (w: f64, h: f64) => void) => () => void` | Observa alteracoes de dimensoes de elemento via ResizeObserver com limpeza automatica. |
| `observeElementVisibility` | `(selector: string, onVisibility: (visible: boolean) => void) => () => void` | Observa interseccao do elemento com o viewport via IntersectionObserver com descarte. |
| `inViewport` | `(selector: string) => () => boolean` | Retorna sinal reativo indicando se o elemento esta visivel no viewport. |
| `createHighlightSearch` | `(selector: string, term: string, highlightClass?: string) => () => void` | Destaca ocorrencias de texto pesquisado dentro de elemento do DOM com limpeza automatica. |
| `createFontLoader` | `(fontFamily: string, fontUrl: string) => Promise<Result<boolean, WebError>>` | Carrega e registra uma fonte web; suporte ausente, entrada inválida e falha de carregamento retornam `WebError`. |
| `isFontAvailable` | `(fontFamily: string) => boolean` | Verifica se a familia de fontes especificada esta disponivel e carregada no documento. |
| `showModalDialog` | `(selector: string) => void` | Abre elemento nativo HTML5 dialog como dialogo modal com backdrop. |
| `closeModalDialog` | `(selector: string) => void` | Fecha elemento nativo HTML5 dialog. |
| `isModalDialogOpen` | `(selector: string) => boolean` | Verifica se elemento nativo HTML5 dialog esta aberto no momento. |
| `animateElement` | `(selector: string, keyframesJson: string, optionsJson?: string) => () => void` | Executa animacoes aceleradas por hardware com rotina de cancelamento. |
| `createKeyframeAnimation` | `(selector: string, keyframesJson: string, optionsJson?: string) => (cmd: string) => void` | Controlador de reproducao Web Animations API (WAAPI) com play, pause, reverse e cancel. |
| `captureElementScreenshot` | `(selector: string) => Promise<Result<string, WebError>>` | Renderiza uma subárvore do DOM em data URL PNG ou retorna um erro estruturado de seletor, DOM, canvas, limite de dimensões ou renderização; as capturas são limitadas a 16.384 pixels por lado e 64 megapixels. |
| `createLazyImage` | `(selector: string, placeholderUrl?: string) => () => void` | Carrega imagens sob demanda quando visiveis no viewport com placeholder desfocado opcional. |
| `createSkeleton` | `(selector: string, animationType?: string) => () => void` | Injeta animacao de carregamento de esqueleto (shimmer ou pulse) no elemento alvo. |
| `createVirtualList` | `(containerSelector: string, totalCount: i32, itemHeight: i32, onRangeChange: (start: i32, end: i32) => void) => () => void` | Virtualiza listas grandes renderizando apenas elementos da janela visivel por rolagem. |
| `createVirtualScrollWindow` | `(totalCount: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32) => string` | Calcula offsets e indices de corte para rolagem virtual retornando inicio, fim e alturas em JSON. |
| `calculateVirtualWindow` | `(totalItems: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32, overscan?: i32) => VirtualWindow` | Limita as entradas a inteiros válidos, mantém o intervalo visível dentro da quantidade de itens mesmo quando scrollTop excede o conteúdo e limita as métricas em pixels a i32::MAX. |
