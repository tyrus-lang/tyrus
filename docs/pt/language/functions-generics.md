---
title: Funções, Closures e Generics
description: Arrow functions, valores de função, closures, funções genéricas, constraints e monomorfização.
---

# Funções, Closures e Generics

tyrus usa arrow functions no estilo TypeScript e valores de função nativos.

## Funções

```tyrus
const add = (left: i32, right: i32): i32 => {
    return left + right;
};

const double = (n: i32): i32 => n * 2;

const greet = (name: string): void => {
    console.log("hello");
    console.log(name); // "name value"
};
```

Assinaturas de função incluem tipos de parâmetros e retorno. Corpos de expressão retornam implicitamente. Uma função non-`void` deve retornar um valor em todo caminho alcançável.

## Valores de Função

```tyrus
const double: (i32) => i32 = (value: i32): i32 => value * 2;
const result: i32 = double(21);
```

Valores de função podem ser armazenados e chamados. Eles podem capturar valores lexicais, sujeitos às regras de ownership e lifetime.

Uma função nomeada é ela mesma um valor de primeira classe: pode ser passada como argumento, atribuída a outro binding e usada como callback de array. Um `const nome = (…) => …` no topo declara uma função nomeada, então o mesmo se aplica a ela.

```tyrus
const double = (value: i32): i32 => value * 2;
const apply = (f: (i32) => i32, v: i32): i32 => f(v);

console.log(apply(double, 21)); // passed as an argument

const numbers: i32[] = [1, 2, 3];
const doubled: i32[] = numbers.map(double); // used as a callback
```

Uma função também pode retornar uma função. O valor retornado preserva seu tipo de função, então o binding que o recebe continua chamável sem anotação.

```tyrus
const makeAdder = (base: i32): (value: i32) => i32 => {
    return (value: i32): i32 => base + value;
};

const add5 = makeAdder(5); // inferred as `(i32) => i32`
console.log(add5(3)); // 8
```

A função retornada também pode ser chamada diretamente, sem um binding no meio. O callee passa a ser uma expressão, e não um nome, então não carrega assinatura para consultar: o tipo dele é o contrato inteiro, e chamar algo que não é valor de função dá `E0618` com o range no callee.

<!-- @include: ../../.fragments/language/functions-generics/immediate-call.md -->

::: warning Captura de dois níveis ainda não é suportada
Uma closure que captura um binding de dois níveis acima, como em `(a) => (b) => (c) => a + b + c`, é rejeitada pela closure conversion. O `tyrus check` hoje aceita e a geração de código falha depois, então a falha aparece no build e não na checagem.
:::


## Parâmetros Mutáveis

```tyrus
const increment = (mut n: i32): i32 => {
    n += 1;
    return n;
};
```

`mut` permite reatribuição dentro do corpo da função sem tornar o binding do chamador mutável.

## Parâmetros Rest

```tyrus
const sum = (...values: i32[]): i32 => {
    let total: i32 = 0;

    for (const value of values) {
        total += value;
    }

    return total;
};

const numbers: i32[] = [1, 2, 3];
console.log(sum(1, 2, 3));   // individual arguments
console.log(sum(...numbers)); // spread of an array
console.log(sum());          // no arguments
```

Um parâmetro rest (`...nome: T[]`) precisa ser o último parâmetro e coleta os argumentos finais em um array. Ele aceita argumentos individuais, um `...spread` de um array existente, nenhum argumento, e qualquer combinação junto de parâmetros fixos iniciais. Argumentos individuais são checados contra o tipo do elemento; um argumento spread é checado contra o tipo do array inteiro.

## Closures

```tyrus
const factor: i32 = 3;
const offset: i32 = 2;
const transform: (i32) => i32 = (value: i32): i32 => value * factor + offset;
console.log(transform(10)); // 32
```

Valores de função usam uma representação nativa de closure com ponteiro de função e ponteiro de ambiente. Callbacks síncronos de arrays funcionais podem capturar valores lexicais sem transferir ownership do recurso capturado.

## Generics

```tyrus
const identity = <T>(value: T): T => value;
const first = <T extends string>(value: T): T => value;

const number: i32 = identity<i32>(42);
const message: string = identity("tyrus");
const constrained: string = first("native");
```

Funções genéricas usam monomorfização nativa: o compilador emite uma especialização LLVM por combinação concreta de tipos. A substituição genérica funciona em arrays, referências, opcionais e tipos de função.
