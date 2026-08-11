---
title: Funções, Closures e Generics
description: Arrow functions, valores de função, closures, funções genéricas, constraints e monomorfização.
---

# Funções, Closures e Generics

tyrus usa arrow functions no estilo TypeScript e valores de função nativos.

## Funções

<!-- @include: ../../.fragments/language/functions-generics/functions.md -->

Assinaturas de função incluem tipos de parâmetros e retorno. Corpos de expressão retornam implicitamente. Uma função non-`void` deve retornar um valor em todo caminho alcançável.

## Valores de Função

<!-- @include: ../../.fragments/language/functions-generics/function-values.md -->

Valores de função podem ser armazenados e chamados. Eles podem capturar valores lexicais, sujeitos às regras de ownership e lifetime.

Uma função nomeada é ela mesma um valor de primeira classe: pode ser passada como argumento, atribuída a outro binding e usada como callback de array. Um `const nome = (…) => …` no topo declara uma função nomeada, então o mesmo se aplica a ela.

<!-- @include: ../../.fragments/language/functions-generics/function-values-passing.md -->

Uma função também pode retornar uma função. O valor retornado preserva seu tipo de função, então o binding que o recebe continua chamável sem anotação.

<!-- @include: ../../.fragments/language/functions-generics/make-adder.md -->

A função retornada também pode ser chamada diretamente, sem um binding no meio. O callee passa a ser uma expressão, e não um nome, então não carrega assinatura para consultar: o tipo dele é o contrato inteiro, e chamar algo que não é valor de função dá `E0618` com o range no callee.

<!-- @include: ../../.fragments/language/functions-generics/immediate-call.md -->

::: warning Captura de dois níveis ainda não é suportada
Uma closure que captura um binding de dois níveis acima, como em `(a) => (b) => (c) => a + b + c`, é rejeitada pela closure conversion. O `tyrus check` hoje aceita e a geração de código falha depois, então a falha aparece no build e não na checagem.
:::


## Parâmetros Mutáveis

<!-- @include: ../../.fragments/language/functions-generics/mutable-parameters.md -->

`mut` permite reatribuição dentro do corpo da função sem tornar o binding do chamador mutável.

## Parâmetros Rest

<!-- @include: ../../.fragments/language/functions-generics/rest-parameters.md -->

Um parâmetro rest (`...nome: T[]`) precisa ser o último parâmetro e coleta os argumentos finais em um array. Ele aceita argumentos individuais, um `...spread` de um array existente, nenhum argumento, e qualquer combinação junto de parâmetros fixos iniciais. Argumentos individuais são checados contra o tipo do elemento; um argumento spread é checado contra o tipo do array inteiro.

## Closures

<!-- @include: ../../.fragments/language/functions-generics/closures.md -->

Valores de função usam uma representação nativa de closure com ponteiro de função e ponteiro de ambiente. Callbacks síncronos de arrays funcionais podem capturar valores lexicais sem transferir ownership do recurso capturado.

## Generics

<!-- @include: ../../.fragments/language/functions-generics/generics.md -->

Funções genéricas usam monomorfização nativa: o compilador emite uma especialização LLVM por combinação concreta de tipos. A substituição genérica funciona em arrays, referências, opcionais e tipos de função.
