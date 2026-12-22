---
title: Switch e Match
description: Renderize o primeiro ramo cuja condição vale, ou um fallback, no tyrus:web.
---

# Switch e Match

`<Switch>` escolhe um entre vários ramos. Ele lê seus filhos `<Match>` em ordem e renderiza os filhos do primeiro cujo `when` é `true`. Quando nenhum é, renderiza seu `fallback`, ou nada.

<SignatureBlock label="Assinatura">Switch(props: SwitchProps): VNode
Match(props: MatchProps): VNode</SignatureBlock>

## Props

| Prop | Tipo | Descrição |
|------|------|-----------|
| `fallback` (`<Switch>`) | `unknown?` | O que renderiza quando nenhum `<Match>` vale. Nada renderiza quando é omitido. |
| `when` (`<Match>`) | `boolean` | A condição deste ramo. O primeiro `<Match>` cuja condição é `true` renderiza seus filhos. |

Importe [`SwitchProps`](./types/switchprops.md) e [`MatchProps`](./types/matchprops.md) apenas quando uma anotação de tipo precisar das interfaces de props.

## Exemplo

<!-- @include: ../../../.fragments/modules/web/switch/example.md -->

## Apenas Filhos `<Match>` Diretos

`<Switch>` lê apenas os elementos `<Match>` escritos diretamente dentro dele. Um componente, uma expressão ou um fragmento dentro de `<Switch>` é recusado com [`E3326`](../../language/errors.md), e um `<Match>` escrito em qualquer outro lugar, como no componente abaixo, é recusado com [`E3327`](../../language/errors.md):

::: danger error
<!-- @include: ../../../.fragments/modules/web/switch/refused.md -->
:::

Escreva cada `<Match>` dentro do próprio `<Switch>` e coloque o que varia entre os ramos nos filhos de cada `<Match>`.

## Ciclo de Vida do Ramo

Trocar de ramo descarta o ramo que sai: seus efeitos e callbacks de limpeza executam, e os sinais criados dentro dele são descartados. Selecionar esse ramo de novo o cria do início. Veja [Ciclo de vida dos owners de componentes](./lifecycle.md#ciclo-de-vida-dos-owners-de-componentes).
