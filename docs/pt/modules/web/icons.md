---
title: Ícones Lucide
description: Uso de assets SVG do Lucide como componentes web do Tyrus.
---

# Ícones Lucide

O Lucide publica assets estáticos independentes de framework, incluindo arquivos SVG individuais, por meio do [`lucide-static`](https://lucide.dev/guide/static/). Consulte os ícones disponíveis no [catálogo de ícones Lucide](https://lucide.dev/icons/).

## Nomes de ícones no Tyrus

Os nomes dos arquivos do Lucide usam kebab-case em letras minúsculas, enquanto os identificadores de componentes Tyrus usam PascalCase. Converta a inicial de cada palavra separada por hífen para maiúscula e remova os hífens: `minus` vira `Minus`, e `square-arrow-left-enter` vira `SquareArrowLeftEnter`. A integração planejada `tyrus:icons/lucide` mapeará esses nomes de componentes para os nomes correspondentes dos arquivos SVG do Lucide.

O módulo `tyrus:icons/lucide` atualmente exporta `Minus` e `Plus`. O scaffold web os importa diretamente, e o compilador inclui no bundle gerado somente as definições dos componentes de ícone importados. O restante do catálogo Lucide e o download sob demanda de outros SVGs estão planejados.

```tyrus
import { Minus, Plus } from "tyrus:icons/lucide";

const CounterButton = () => (
    <div>
        <button type="button" aria-label="Decrease count"><Minus /></button>
        <button type="button" aria-label="Increase count"><Plus /></button>
    </div>
);
```

O compilador atual mapeia os nomes de componentes PascalCase suportados para suas definições SVG. Conforme o catálogo crescer, o Tyrus mapeará nomes como `SquareArrowLeftEnter` para `square-arrow-left-enter.svg`, baixará apenas os SVGs solicitados para um cache local versionado e manterá os builds do navegador sem requisições a CDN em tempo de execução.

## Licença

O projeto Lucide é distribuído sob a licença ISC. Alguns ícones, incluindo `minus` e `plus`, derivam do Feather e também são cobertos pela licença MIT. Consulte a [licença upstream do Lucide](https://github.com/lucide-icons/lucide/blob/main/LICENSE) e preserve os avisos aplicáveis ao redistribuir arquivos de ícones ou cópias geradas.
