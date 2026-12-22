---
title: Renderização Condicional
description: Escolha o que um componente renderiza com ternário, fragmento vazio, Show ou Switch e Match no tyrus:web.
---

# Renderização Condicional

Um componente escolhe o que renderizar com uma expressão que pode mudar: um ternário para dois ramos, [`<Show>`](./show.md) para uma condição com fallback, e [`<Switch>` com `<Match>`](./switch.md) para várias condições. Cada um acompanha os sinais que lê e troca de ramo quando eles mudam.

## Ternário

`condição ? a : b` escolhe entre dois valores: dois textos, dois elementos ou um de cada. Escrito no JSX, ele é avaliado de novo sempre que um sinal que ele lê muda.

<!-- @include: ../../../.fragments/modules/web/conditional-rendering/ternary.md -->

`<Show when={condição} fallback={b}>a</Show>` é a mesma escolha escrita como componente: renderiza seus filhos enquanto a condição vale e seu `fallback` caso contrário. Os botões acima, escritos com `<Show>`:

<!-- @include: ../../../.fragments/modules/web/conditional-rendering/ternary-show.md -->

## Não Renderizar Nada

Um fragmento vazio, `<></>`, não renderiza nada. Use-o como o ramo de um ternário que não deve deixar nenhum elemento:

<!-- @include: ../../../.fragments/modules/web/conditional-rendering/nothing.md -->

## Show

`<Show when={condição}>` renderiza seus filhos enquanto a condição vale e seu `fallback` caso contrário. Ele aceita vários filhos, o que evita repetir a mesma condição em cada um. Veja [Show](./show.md).

## Switch e Match

`<Switch>` renderiza o primeiro `<Match>` cujo `when` vale, ou seu `fallback` quando nenhum vale. Veja [Switch e Match](./switch.md).

## `&&` Não Renderiza

`&&` combina dois valores `boolean` e produz um `boolean`; ele não renderiza o operando da direita. Um elemento escrito depois de `&&` é recusado pelo `tyrus check`:

::: danger error
<!-- @include: ../../../.fragments/modules/web/conditional-rendering/and.md -->
:::

Escreva `condição ? <elemento /> : <></>` ou envolva o elemento em `<Show when={condição}>`. O editor oferece a primeira reescrita como Quick Fix.

## `if` no Corpo do Componente

O corpo de um componente executa uma vez, quando o componente é criado. Um `if` ali lê sua condição uma única vez: o componente mantém o ramo que escolheu primeiro e não acompanha mudanças posteriores do sinal.

<!-- @include: ../../../.fragments/modules/web/conditional-rendering/if-once.md -->

Escreva a condição dentro do JSX retornado, onde ela é lida de novo a cada mudança:

<!-- @include: ../../../.fragments/modules/web/conditional-rendering/if-fixed.md -->
