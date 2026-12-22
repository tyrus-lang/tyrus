---
title: Temporizadores e Agendamento
description: Execute código após um atraso, em intervalos, antes do próximo quadro ou quando o navegador está ocioso no tyrus:web.
---

# Temporizadores e Agendamento

Estas funções agendam trabalho na página: uma vez após um atraso, repetidamente, antes do próximo quadro ou quando o navegador está ocioso. Um temporizador pertence ao componente cujo código o criou, como descrito em [onMount & onCleanup](./lifecycle.md).

## Funções

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `setInterval` | `(fn: () => void, ms: i32) => i32` | Executa repetidamente uma função com um intervalo fixo em milissegundos. |
| `clearInterval` | `(id: i32) => void` | Cancela uma repetição previamente iniciada por `setInterval`. |
| `setTimeout` | `(fn: () => void, ms: i32) => i32` | Agenda a execução de uma função após um atraso em milissegundos. |
| `clearTimeout` | `(id: i32) => void` | Cancela um timeout previamente agendado por `setTimeout`. |
| `requestAnimationFrame` | `(fn: () => void) => i32` | Enfileira um retorno de chamada antes da próxima repintura do navegador. |
| `cancelAnimationFrame` | `(id: i32) => void` | Cancela uma requisição de quadro de animação agendada anteriormente. |
| `requestIdleCallback` | `(fn: () => void) => i32` | Agenda tarefa de baixa prioridade durante períodos ociosos da thread de UI. |
| `cancelIdleCallback` | `(id: i32) => void` | Cancela uma tarefa ociosa agendada previamente. |
| `createIdleCallback` | `(onIdle: (timeRemaining: f64) => void, timeoutMs?: i32) => () => void` | Posterga tarefas de baixa prioridade para periodos ociosos do navegador via requestIdleCallback. |
| `sleep` | `(ms: i32) => Promise<void>` | Pausa a execucao assincrona pela quantidade especificada de milissegundos. |
| `performanceNow` | `() => f64` | Retorna um carimbo de data/hora de alta resolução em milissegundos. |
| `performanceMark` | `(markName: string) => void` | Cria uma marca temporal na linha do tempo de desempenho do navegador. |
| `performanceMeasure` | `(measureName: string, startMark?: string, endMark?: string) => f64` | Mede a duracao decorrida entre marcas de desempenho em milissegundos. |
| `clearPerformanceMarks` | `(name?: string) => void` | Limpa marcas de desempenho armazenadas da memoria do navegador. |
| `clearPerformanceMeasures` | `(name?: string) => void` | Limpa medicoes de desempenho armazenadas da memoria do navegador. |
| `createDebounceDispatcher` | `(delayMs: i32, onTrigger: (arg: string) => void) => (arg: string) => void` | Adia execucao de eventos de string ate transcorrer periodo de inatividade em milissegundos. |
| `createThrottleDispatcher` | `(intervalMs: i32, onTrigger: (arg: string) => void) => (arg: string) => void` | Limita taxa de disparo de eventos de string para no maximo uma vez a cada intervalo de milissegundos. |
| `createIdleTimer` | `(timeoutMs: i32, onIdle: () => void, onActive?: () => void) => () => void` | Aciona callback de inatividade apos duracao especificada sem interacao. |
| `createFps` | `(onFps: (fps: i32) => void) => () => void` | Mede a taxa de quadros de renderizacao e reporta FPS a cada segundo. |
| `createFpsMeter` | `(onFpsUpdate: (fps: i32) => void) => () => void` | Mede taxa de quadros de renderizacao via requestAnimationFrame emitindo quadros por segundo. |
| `computeMetrics` | `(numbersJson: string) => string` | Calcula métricas estatísticas (média, desvio padrão, mínimo, máximo, mediana, p95, p99) em JSON, ignora valores não finitos e usa percentis pelo método nearest-rank. Entradas inválidas ou vazias retornam `{}`. |
| `createAdaptiveRate` | `(baseIntervalMs: i32, onTick: () => void) => () => void` | Usa 2,5 vezes o intervalo base quando a bateria está abaixo de 20% e não está carregando; o descarte cancela o trabalho pendente, inclusive uma consulta de bateria em andamento. |
