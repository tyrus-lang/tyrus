---
title: Lucide
description: Uso de ícones SVG do Lucide como componentes Tyrus removíveis pelo tree-shaking.
---

# Lucide

O Lucide publica assets SVG estáticos independentes de framework por meio do [`lucide-static`](https://lucide.dev/guide/static/). Consulte o [catálogo de ícones Lucide](https://lucide.dev/icons/) oficial.

## Nomes de ícones no Tyrus

Os nomes dos arquivos do Lucide usam kebab-case em letras minúsculas, enquanto os identificadores de componentes Tyrus usam PascalCase. Coloque em maiúscula a inicial de cada palavra separada por hífen e remova os hífens: `minus` vira `Minus`, e `square-arrow-left-enter` vira `SquareArrowLeftEnter`.

O módulo nativo `tyrus:icons/lucide` atualmente exporta `Minus`, `Plus` e `ScreenShare`. Os ícones importados são compilados como SVG inline, e o bundle gerado inclui somente as definições dos ícones importados. O conjunto atualmente suportado é intencionalmente menor que o catálogo completo do Lucide.

```tyrus
import { Minus, Plus, ScreenShare } from "tyrus:icons/lucide";

const CounterButton = () => (
    <div>
        <button type="button" aria-label="Decrease count"><Minus size="48" /></button>
        <button type="button" aria-label="Increase count"><Plus size="48" /></button>
        <ScreenShare size="24" color="currentColor" strokeWidth={1.5} class="screen-share" ariaLabel="Share screen" />
    </div>
);
```

Os componentes Lucide aceitam as dimensões opcionais `size`, `width` e `height` como strings ou inteiros. `size` tem valor padrão `18` e define as duas dimensões; `width` e `height` explícitos o substituem independentemente. As propriedades opcionais `color` e `strokeWidth` personalizam o traço, cujo padrão é `currentColor` e largura `2`. A propriedade `class` é encaminhada ao elemento SVG. Por padrão, os ícones ficam ocultos para tecnologias assistivas; `ariaLabel` atribui o papel de imagem e um nome acessível, enquanto `ariaHidden` pode substituir explicitamente o padrão quando não há um rótulo. Os ícones são SVG inline e não exigem requisições de rede em tempo de execução.

## Licença

O Lucide é distribuído sob a licença ISC. Alguns ícones, incluindo `minus` e `plus`, derivam do Feather e também são cobertos pela licença MIT. Consulte a [licença upstream do Lucide](https://github.com/lucide-icons/lucide/blob/main/LICENSE) e preserve os avisos aplicáveis ao redistribuir assets de ícones ou cópias geradas.
