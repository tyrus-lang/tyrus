---
title: Ícones Lucide
description: Uso de assets SVG do Lucide como componentes web do Tyrus.
---

# Ícones Lucide

O Lucide publica assets estáticos independentes de framework, incluindo arquivos SVG individuais, por meio do [`lucide-static`](https://lucide.dev/guide/static/). Consulte os ícones disponíveis no [catálogo de ícones Lucide](https://lucide.dev/icons/).

## Nomes de ícones no Tyrus

Os nomes dos arquivos do Lucide usam kebab-case em letras minúsculas, enquanto os identificadores de componentes Tyrus usam PascalCase. Converta a inicial de cada palavra separada por hífen para maiúscula e remova os hífens: `minus` vira `Minus`, e `square-arrow-left-enter` vira `SquareArrowLeftEnter`. A integração planejada `tyrus:icons/lucide` mapeará esses nomes de componentes para os nomes correspondentes dos arquivos SVG do Lucide.

O scaffold web atualmente inclui componentes SVG locais `Minus` e `Plus` para você experimentar a renderização de ícones em JSX. Eles são componentes do projeto importados de `#/components/icons/Minus` e `#/components/icons/Plus`; o import do pacote `tyrus:icons/lucide` ainda não está disponível.

```tyrus
const Minus = () => (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
        <path d="M5 12h14" />
    </svg>
);

const CounterButton = () => (
    <button type="button" aria-label="Decrease count">
        <Minus />
    </button>
);
```

Quando a integração do pacote for implementada, o import pretendido usará nomes PascalCase, enquanto o compilador os mapeará para assets SVG individuais em kebab-case. Somente os ícones importados deverão entrar no bundle do projeto; as aplicações não precisarão fazer requisições em tempo de execução a um CDN do Lucide.

## Licença

O projeto Lucide é distribuído sob a licença ISC. Alguns ícones, incluindo `minus` e `plus`, derivam do Feather e também são cobertos pela licença MIT. Consulte a [licença upstream do Lucide](https://github.com/lucide-icons/lucide/blob/main/LICENSE) e preserve os avisos aplicáveis ao redistribuir arquivos de ícones ou cópias geradas.
