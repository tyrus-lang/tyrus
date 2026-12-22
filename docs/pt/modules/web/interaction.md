---
title: Interação, Gestos e Animação
description: Trate atalhos, cliques fora, hover, arrasto, swipe, zoom e armadilhas de foco, e anime valores no tyrus:web.
---

# Interação, Gestos e Animação

Estas funções ligam comportamento a elementos encontrados por um seletor CSS. Cada uma retorna uma função de descarte quando instala listeners; listeners instalados dentro de um componente são removidos junto com ele.

## Funções

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `onShortcut` | `(keyCombo: string, handler: () => void) => () => void` | Registra um atalho de teclado global com descarte automático. |
| `createHotkeys` | `(combo: string, handler: () => void) => () => void` | Registra combinacao de atalho de teclado global com funcao de limpeza. |
| `onClickOutside` | `(selector: string, handler: () => void) => () => void` | Ouve cliques fora do elemento correspondente retornando funcao de limpeza. |
| `createClickAwayListener` | `(targetSelector: string, onClickAway: () => void) => () => void` | Dispara o callback em cliques fora do alvo e respeita os caminhos compostos de eventos em Shadow DOM aberto. |
| `onHover` | `(selector: string, onEnter: () => void, onLeave: () => void) => () => void` | Ouve eventos de entrada e saida de mouse no elemento correspondente. |
| `createHoverCard` | `(targetSelector: string, cardSelector: string, delayMs?: i32) => () => void` | Controla visibilidade de card popover ao passar o mouse com atraso configuravel. |
| `createLongPress` | `(selector: string, delayMs: i32, onLongPress: () => void) => () => void` | Detecta gesto de toque ou clique sustentado no elemento alvo. |
| `createLongPressListener` | `(selector: string, delayMs: i32, onLongPress: () => void) => () => void` | Detecta um pressionamento sustentado de mouse ou toque; movimento, soltura, cancelamento do toque, cancelamento do ponteiro, descarte do owner ou a função retornada cancelam o trabalho pendente. O atraso `0` é aceito. |
| `createDraggable` | `(selector: string, onDrag: (x: f64, y: f64) => void) => () => void` | Vincula listeners de arrasto com ponteiro e emite deltas relativos. |
| `createSortableList` | `(containerSelector: string, onReorder: (from: i32, to: i32) => void) => () => void` | Reordenacao de lista por arrastar e soltar com callback de novos indices e limpeza. |
| `createSwipe` | `(selector: string, threshold: f64, onSwipe: (direction: string) => void) => () => void` | Detecta gestos de deslize por toque emitindo direcao esquerda, direita, cima ou baixo. |
| `createPinchZoom` | `(selector: string, onScale: (scale: f64) => void) => () => void` | Detecta gestos de pinca multitoque e informa o fator de escala relativo. |
| `createPanZoom` | `(containerSelector: string, optionsJson?: string) => () => void` | Tela interativa de movimentacao e zoom com arrasto de ponteiro e roda do mouse. |
| `createWheelZoom` | `(selector: string, onZoom: (factor: f64) => void) => () => void` | Captura eventos de rolagem da roda do mouse calculando fator de zoom suavizado. |
| `createFloating` | `(refSelector: string, floatSelector: string, placement?: string) => void` | Posiciona menu suspenso ou tooltip flutuante com deteccao de colisao. |
| `createFocusTrap` | `(selector: string) => () => void` | Restringe navegacao por Tab dentro de conteiner modal com restauracao automatica. |
| `createFocusTrapContainer` | `(containerSelector: string) => () => void` | Move o foco para dentro do contêiner, percorre os elementos focáveis atuais com Tab e Shift+Tab, torna temporariamente focável um contêiner vazio, restaura o foco anterior no descarte e remove seu listener com o owner. |
| `trapFocusWithin` | `(selector: string) => () => void` | Aprisiona navegacao por foco do teclado estritamente dentro de container modal. |
| `announce` | `(message: string) => void` | Injeta mensagem acessível em uma região viva ARIA. |
| `createA11yAnnouncer` | `() => (message: string, politeness?: string) => void` | Cria regiao live de acessibilidade para leitores de tela com atualizacoes dinamicas de texto. |
| `createSpring` | `(initial: f64, stiffness?: f64, damping?: f64) => [f64, (target: f64) => void]` | Cria uma mola fisica reativa que rastreia um valor numerico alvo. |
| `createTween` | `(initial: f64, durationMs?: f64, easing?: string) => [f64, (target: f64) => void]` | Cria um sinal de interpolacao numerica suave com transicao configuravel. |
| `createRipple` | `(selector: string, color?: string) => () => void` | Dispara efeito visual de ondulacao dinamica no exato ponto de contato do ponteiro. |
| `createClickRipple` | `(selector: string) => () => void` | Anexa animacao de ondulacao ripple ao elemento interativo em resposta ao clique. |
| `createTilt` | `(selector: string, maxAngle?: f64) => () => void` | Aplica efeito paralaxe de inclinacao 3D interativo no mouse com redefinicao suave. |
| `createInteractionTelemetry` | `(componentName: string, onSample: (metricJson: string) => void) => () => void` | Coleta telemetria de interacao de usuarios reais e latencia de cliques. |
