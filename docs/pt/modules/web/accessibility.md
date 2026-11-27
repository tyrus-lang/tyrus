---
title: Diagnósticos de acessibilidade JSX
description: Avisos do compilador e do editor para problemas comuns de acessibilidade em templates JSX.
---

# Diagnósticos de acessibilidade JSX

O compilador e o Language Server avisam sobre problemas comuns de acessibilidade em templates JSX. As verificações ajudam a encontrar nomes acessíveis ausentes, referências locais a IDs inválidas e handlers de clique que só funcionam com ponteiro, sem bloquear builds para casos que exigem avaliação humana.

## Nomes acessíveis

Botões e links sem texto visível precisam de um nome acessível, como `aria-label` ou `aria-labelledby`. Controles de formulário precisam de um label, `aria-label` ou `aria-labelledby`; o label pode envolver o controle ou associá-lo ao `id` por meio de `for`.

```tyr
const Search = () => (
    <>
        <label for="query">Search</label>
        <input id="query" type="search" />
        <button aria-label="Clear search">Clear</button>
    </>
);
```

## Referências a IDs e interação por teclado

Os valores estáticos de `aria-labelledby`, `aria-describedby`, `aria-controls`, `aria-owns`, `aria-flowto`, `aria-details` e `aria-errormessage` são verificados contra IDs na mesma raiz JSX. Referências estáticas de `label for` passam pela mesma verificação. Um elemento interativo nativo, como `button` ou um link com `href`, oferece comportamento de teclado integrado; um elemento não nativo com `onClick` também deve fornecer `onKeyDown` ou `onKeyUp`.

```tyr
const openHelp = (): void => {};

const DialogTrigger = () => (
    <>
        <button aria-controls="help-panel" onClick={openHelp}>Help</button>
        <section id="help-panel" aria-labelledby="help-title">
            <h2 id="help-title">Help</h2>
        </section>
    </>
);
```

## Limites

Essas verificações são uma análise estática conservadora, não uma auditoria WCAG completa. Expressões dinâmicas de ID, IDs criados fora da mesma raiz JSX, semântica de componentes personalizados, contraste visual, ordem de foco e conteúdo gerado em runtime exigem revisão ou teste no navegador. O compilador não inventa textos nem IDs em Quick Fixes porque esses valores dependem da intenção da aplicação. Use o range do aviso e a sugestão `help:` para corrigir o problema.
