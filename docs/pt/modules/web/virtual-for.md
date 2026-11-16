---
title: Listas Virtualizadas
description: Um `<VirtualFor>` renderiza apenas a parte visível de uma coleção grande, além de uma margem configurável. As linhas precisam ter altura fixa e positiva para que a geometria dos espaçadores permaneça exata durante a rolagem.
---

# Listas Virtualizadas

Um `<VirtualFor>` renderiza apenas a parte visível de uma coleção grande, além de uma margem configurável. As linhas precisam ter altura fixa e positiva para que a geometria dos espaçadores permaneça exata durante a rolagem.

Use `keyBy` para dar uma identidade estável a cada linha. O valor precisa ser uma propriedade própria com uma string única ou um número finito. Dimensões inválidas, chaves ausentes ou duplicadas e a falta da função de renderização são reportadas como erros de runtime.

Esta primeira versão aceita linhas com altura fixa e uma área de visualização com altura fixa. Para conteúdo de altura variável, use `<For>` ou meça e normalize as alturas antes de renderizar. O componente usa o contêiner de rolagem do navegador e não instala timers nem listeners globais.

Quando a própria região de rolagem está em foco, Seta para cima/baixo avança uma linha, Page Up/Down avança uma área de visualização e Home/End vai ao início ou ao fim. Eventos de teclado originados em controles dentro de uma linha não são interceptados.

O exemplo mantém apenas uma pequena janela de 10.000 registros no DOM. O callback recebe o índice original da coleção, inclusive após a rolagem.

A altura virtual total é limitada ao intervalo de pixels com sinal de 32 bits (2.147.483.647 px); coleções maiores falham explicitamente em vez de produzir posições incorretas nos espaçadores.

```tyr
import { VirtualFor, VirtualForProps } from "tyrus:web";

type Row = { id: i32, label: string };
const rows: Row[] = [{ id: 0, label: "Record 0" }, { id: 1, label: "Record 1" }];

export const LargeList = () => (
    <VirtualFor each={rows} itemHeight={36} height={360} overscan={4} keyBy="id" aria-label="Records">
        {(row: Row, index: usize) => <div class="row">{index}: {row.label}</div>}
    </VirtualFor>
);
```

`VirtualForProps` describes the component properties. `itemHeight` and `height` are pixel values. `overscan` defaults to 3 rows before and after the visible range. `fallback` is rendered for an empty collection; `className` and `aria-label` are forwarded to the scroll container.
