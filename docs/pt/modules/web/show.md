---
title: Show
description: Renderize filhos enquanto uma condição vale, e um fallback caso contrário, no tyrus:web.
---

# Show

`<Show>` renderiza seus filhos enquanto `when` é `true` e seu `fallback` caso contrário. Um `when` que lê um sinal troca de ramo sempre que o sinal muda.

<SignatureBlock label="Assinatura">Show(props: ShowProps): VNode</SignatureBlock>

## Props

| Prop | Tipo | Descrição |
|------|------|-----------|
| `when` | `boolean` | A condição. Os filhos renderizam enquanto ela é `true`. |
| `fallback` | `unknown?` | O que renderiza enquanto `when` é `false`. Nada renderiza quando é omitido. |

Importe [`ShowProps`](./types/showprops.md) apenas quando uma anotação de tipo precisar da interface de props.

## Exemplo

<!-- @include: ../../../.fragments/modules/web/show/example.md -->

## Ciclo de Vida do Ramo

Trocar de ramo descarta o ramo que sai: seus efeitos e callbacks de limpeza executam, e os sinais criados dentro dele são descartados. Selecionar esse ramo de novo o cria do início. Veja [Ciclo de vida dos owners de componentes](./lifecycle.md#ciclo-de-vida-dos-owners-de-componentes).
